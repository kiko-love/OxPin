using System;
using System.Diagnostics;
using System.Threading;
using System.Windows.Forms;

// Reuse the immutable v0.5 desktop fixture and the same timings on the preview branch.
partial class DesktopLab {
    public static int ValidatePreview(string suite) {
        SetProcessDPIAware();
        sw=Screen.PrimaryScreen.Bounds.Width;
        sh=Screen.PrimaryScreen.Bounds.Height;
        if(sw<760 || sh<560)return 91;
        var thread=new Thread(Fixture);
        thread.IsBackground=true;
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin";
        if(suite=="Fixture"){Focus();Thread.Sleep(600000);return 0;}
        if(suite=="Quick")return Quick();
        if(suite=="Studio")return Studio();
        Focus();
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try {
            Measure(0,"drag");
            foreach(string mode in new[]{"drag","snap","stationary","cancel"}){
                int rounds=mode=="drag"?12:(mode=="snap"?6:3);
                for(int i=1;i<=rounds;i++)Measure(i,mode);
            }
        } finally {timeEndPeriod(1);}
        return 0;
    }
}

class PreviewLab {
    [STAThread] static int Main(string[] args) {
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/preview/desktop-platforms" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0)return 90;
        return DesktopLab.ValidatePreview(args[0]);
    }
}
