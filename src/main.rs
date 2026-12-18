#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release

mod app;
mod calibrate;
mod config;
mod devices;
mod dsp;
mod engine;
#[cfg(windows)]
mod driver_setup;
#[cfg(windows)]
mod winaudio;

#[cfg(windows)]
fn attach_parent_console() {
    // Release builds have no console of their own; borrow the terminal we were started from.
    extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--list" || a == "--selftest" || a == "--calibrate" || a == "--default-output" || a == "--install-driver" || a == "--uninstall-driver") {
        attach_parent_console();
    }
    if std::env::args().any(|a| a == "--list") {
        let d = devices::DeviceLists::scan();
        println!("Recording devices:");
        d.inputs.iter().for_each(|n| println!("  {n}"));
        println!("Output devices:");
        d.outputs.iter().for_each(|n| println!("  {n}"));
        return Ok(());
    }

    // Setup (used by the installer, needs admin):
    //   bt-surround --install-driver "<path to BtSurroundVad.inf>"
    //   bt-surround --uninstall-driver
    #[cfg(windows)]
    match std::env::args().nth(1).as_deref() {
        Some("--install-driver") => {
            let inf = std::env::args().nth(2).unwrap_or_else(|| "BtSurroundVad.inf".into());
            match driver_setup::install(std::path::Path::new(&inf)) {
                Ok(()) => println!("BT Surround driver installed"),
                Err(e) => {
                    eprintln!("driver install failed: {e:#}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("--uninstall-driver") => {
            match driver_setup::uninstall() {
                Ok(log) => log.iter().for_each(|l| println!("{l}")),
                Err(e) => {
                    eprintln!("driver removal failed: {e:#}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        _ => {}
    }

    // Diagnostic: bt-surround --default-output            -> print the default playback devices
    //             bt-surround --default-output "<name>"   -> make <name> the default
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--default-output") {
        let result = match std::env::args().nth(2) {
            Some(name) => winaudio::set_default_by_name(&name).map(|_| println!("default output -> {name}")),
            None => winaudio::current_defaults().map(|d| {
                let n = |e: &Option<winaudio::Endpoint>| e.as_ref().map(|e| e.name.clone()).unwrap_or_default();
                println!("multimedia:     {}\ncommunications: {}", n(&d.multimedia), n(&d.communications));
            }),
        };
        if let Err(e) = result {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return Ok(());
    }

    // Diagnostic: bt-surround --selftest "<loopback source output>" "<speaker output>"
    // Routes the source to the speaker for 8 s and prints the buffer controller stats.
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 4 && args[1] == "--selftest" {
        use std::sync::atomic::Ordering::Relaxed;
        let mut cfg = config::Config::default();
        cfg.source = Some(config::Source { device: args[2].clone(), loopback: true });
        cfg.speakers[0].device = Some(args[3].clone());
        let engine = match engine::Engine::start(&cfg) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("start failed: {e:#}");
                std::process::exit(1);
            }
        };
        println!("{}", engine.info);
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let s = &engine.shared.speakers[0];
            println!(
                "captured {:>7} frames | buffer {:>5.1} ms (target {:.0}) | trim {:+6.0} ppm | underruns {} | err {:?}",
                engine.shared.frames_captured.load(Relaxed),
                s.fill_ms.load(),
                cfg.safety_ms,
                s.drift_ppm.load(),
                s.underruns.load(Relaxed),
                engine.error()
            );
        }
        return Ok(());
    }

    // Diagnostic: bt-surround --calibrate "<loopback source>" "<left speaker>" "<right speaker>" [right_delay_ms]
    // Runs the real router + microphone calibration and prints the result.
    if args.len() >= 5 && args[1] == "--calibrate" {
        let mut cfg = config::Config::default();
        cfg.source = Some(config::Source { device: args[2].clone(), loopback: true });
        cfg.speakers[0].device = Some(args[3].clone());
        cfg.speakers[1].device = Some(args[4].clone());
        cfg.speakers[1].delay_ms = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let engine = match engine::Engine::start(&cfg) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("start failed: {e:#}");
                std::process::exit(1);
            }
        };
        println!("{}", engine.info);
        println!("initial delays: L {} ms, R {} ms", cfg.speakers[0].delay_ms, cfg.speakers[1].delay_ms);
        std::thread::sleep(std::time::Duration::from_secs(2)); // let buffers settle
        let state = std::sync::Arc::new(std::sync::Mutex::new(calibrate::CalState::Idle));
        for s in &engine.shared.speakers {
            s.peak.store(0.0);
        }
        let result = calibrate::run(engine.shared.clone(), None, 0, 1, state);
        for (i, s) in engine.shared.speakers.iter().enumerate() {
            println!("speaker {i} output peak during calibration: {:.3}", s.peak.load());
        }
        let report = |label: &str, r: &calibrate::CalResult| {
            println!(
                "{label}: right heard {:+.1} ms vs left | spread {:.1} ms | confidence {:.0}x | delays now L {:.1} ms, R {:.1} ms",
                r.right_late_ms, r.spread_ms, r.confidence, r.left_delay_ms, r.right_delay_ms
            )
        };
        let r = match result {
            Ok(r) => r,
            Err(e) => {
                eprintln!("calibration failed: {e:#}");
                std::process::exit(1);
            }
        };
        report("measure", &r);

        // Apply in the same session, then measure again: should read ~0 ms.
        engine.shared.speakers[0].delay_ms.store(r.left_delay_ms);
        engine.shared.speakers[1].delay_ms.store(r.right_delay_ms);
        std::thread::sleep(std::time::Duration::from_secs(2));
        let state = std::sync::Arc::new(std::sync::Mutex::new(calibrate::CalState::Idle));
        match calibrate::run(engine.shared.clone(), None, 0, 1, state) {
            Ok(v) => report("verify ", &v),
            Err(e) => eprintln!("verify failed: {e:#}"),
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("BT Surround")
            .with_inner_size([620.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native("BT Surround", options, Box::new(|_cc| Ok(Box::new(app::App::new()))))
}
