# Prints volume / mute for every active audio endpoint (render + capture).
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
  int f(); int g(); int h();
  int SetMasterVolumeLevel(float l, Guid c); int SetMasterVolumeLevelScalar(float l, Guid c);
  int GetMasterVolumeLevel(out float l); int GetMasterVolumeLevelScalar(out float l);
  int a(); int b(); int c(); int d();
  int SetMute(bool m, Guid c); int GetMute(out bool m);
}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice {
  int Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o);
  int OpenPropertyStore(int a, out IPropertyStore s);
  int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
}
[Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IPropertyStore { int GetCount(out int c); int GetAt(int i, out PKey k); int GetValue(ref PKey k, out PropVar v); }
[StructLayout(LayoutKind.Sequential)] struct PKey { public Guid fmtid; public int pid; }
[StructLayout(LayoutKind.Explicit)] struct PropVar { [FieldOffset(0)] public short vt; [FieldOffset(8)] public IntPtr p; }
[Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceCollection { int GetCount(out int c); int Item(int i, out IMMDevice d); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int EnumAudioEndpoints(int flow, int mask, out IMMDeviceCollection c); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
public static class Vol {
  public static string Dump() {
    var sb = new System.Text.StringBuilder();
    var e = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
    for (int flow = 0; flow < 2; flow++) {
      IMMDeviceCollection col; e.EnumAudioEndpoints(flow, 1, out col);
      int n; col.GetCount(out n);
      for (int i = 0; i < n; i++) {
        IMMDevice d; col.Item(i, out d);
        IPropertyStore ps; d.OpenPropertyStore(0, out ps);
        var k = new PKey { fmtid = new Guid("a45c254e-df1c-4efd-8020-67d146a850e0"), pid = 14 };
        PropVar v; ps.GetValue(ref k, out v);
        string name = Marshal.PtrToStringUni(v.p);
        var iid = typeof(IAudioEndpointVolume).GUID; object o;
        d.Activate(ref iid, 23, IntPtr.Zero, out o);
        var ev = (IAudioEndpointVolume)o; float l; bool m;
        ev.GetMasterVolumeLevelScalar(out l); ev.GetMute(out m);
        sb.AppendLine(string.Format("{0,-7} {1,-45} volume {2,3:0}%  muted {3}", flow == 0 ? "output" : "input", name, l * 100, m));
      }
    }
    return sb.ToString();
  }
}
"@
[Vol]::Dump()

