use crate::config::{Config, Source};
use cpal::traits::{DeviceTrait, HostTrait};

#[derive(Default, Clone)]
pub struct DeviceLists {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

impl DeviceLists {
    pub fn scan() -> DeviceLists {
        let host = cpal::default_host();
        DeviceLists {
            inputs: host
                .input_devices()
                .map(|it| it.filter_map(|d| d.name().ok()).collect())
                .unwrap_or_default(),
            outputs: host
                .output_devices()
                .map(|it| it.filter_map(|d| d.name().ok()).collect())
                .unwrap_or_default(),
        }
    }

    /// Every possible audio source: recording devices plus loopback of every output.
    pub fn sources(&self) -> Vec<Source> {
        let mut v: Vec<Source> =
            self.inputs.iter().map(|n| Source { device: n.clone(), loopback: false }).collect();
        v.extend(self.outputs.iter().map(|n| Source { device: n.clone(), loopback: true }));
        v
    }

    /// Fill in sensible defaults on first launch.
    pub fn autodetect(&self, cfg: &mut Config) {
        // Our own virtual device always wins; otherwise keep a working choice, or fall back.
        if let Some(ours) = self.outputs.iter().find(|n| n.contains("BT Surround")) {
            let ours = Source { device: ours.clone(), loopback: true };
            let current_ok = cfg.source.as_ref().is_some_and(|s| s.device.contains("BT Surround"));
            if !current_ok {
                cfg.source = Some(ours);
            }
        }
        if cfg.source.is_none() {
            cfg.source = self
                .inputs
                .iter()
                .find(|n| n.contains("CABLE Output"))
                .map(|n| Source { device: n.clone(), loopback: false })
                .or_else(|| {
                    self.outputs
                        .iter()
                        .find(|n| n.contains("Steam Streaming Speakers") || n.contains("CABLE Input"))
                        .map(|n| Source { device: n.clone(), loopback: true })
                });
        }
        let mut jbl = self.outputs.iter().filter(|n| {
            let l = n.to_lowercase();
            l.contains("jbl") || l.contains("flip")
        });
        for sp in cfg.speakers.iter_mut() {
            if sp.device.is_none() {
                sp.device = jbl.next().cloned();
            }
        }
    }
}

pub fn find_input(host: &cpal::Host, name: &str) -> Option<cpal::Device> {
    host.input_devices().ok()?.find(|d| d.name().map(|n| n == name).unwrap_or(false))
}

pub fn find_output(host: &cpal::Host, name: &str) -> Option<cpal::Device> {
    host.output_devices().ok()?.find(|d| d.name().map(|n| n == name).unwrap_or(false))
}
