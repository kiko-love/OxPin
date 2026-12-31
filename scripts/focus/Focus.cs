using System;
using System.Threading;
using System.Windows.Forms;
using System.Drawing;
using System.Diagnostics;

class FocusProbe{
    [STAThread] static int Main(){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v030" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0)return 90;
        return DesktopLab.RunFocus();
    }
}
partial class DesktopLab{
    public static int RunFocus(){
        SetProcessDPIAware();sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin";
        FixtureScroll card=null;
        form.Invoke((Action)delegate{
            card=new FixtureScroll{Bounds=new Rectangle(85,115,551,341)};
            form.Controls.Add(card);card.BringToFront();card.Render(0);
        });
        SelectArea();Tap(79);Thread.Sleep(1150);StudioFocus(true);Tap(51);Thread.Sleep(300);Tap(13);Thread.Sleep(800);Tap(27);
        const string expected="https://example.invalid/00123";
        int failures=0;
        for(int i=0;i<3;i++){
            try{VerifyCode(card);Console.WriteLine("SHORTCUT verified");}
            catch(Exception e){
                Console.WriteLine("FIRST {0} foreground={1} visible={2} clipboard={3}",e.Message,IsApp(GetForegroundWindow()),Overlay(),Clipboard.GetText().Length);
                for(int m=0;m<40;m++){Application.DoEvents();Thread.Sleep(15);}
                Console.WriteLine("PUMP foreground={0} visible={1} equal={2}",IsApp(GetForegroundWindow()),Overlay(),Clipboard.GetText()==expected);
                if(Clipboard.GetText()!=expected)failures++;
                if(Overlay()){
                    Key(17,false);Thread.Sleep(75);Tap(13);Key(17,true);Thread.Sleep(300);
                    Console.WriteLine("SPACED foreground={0} visible={1} equal={2}",IsApp(GetForegroundWindow()),Overlay(),Clipboard.GetText()==expected);
                }
                if(Overlay()){
                    SetCursorPos(584,690);Thread.Sleep(120);MouseClick(2,4);Thread.Sleep(450);
                    Console.WriteLine("BUTTON visible={0} equal={1}",Overlay(),Clipboard.GetText()==expected);
                }
                if(Overlay()){Tap(27);Tap(27);}
            }
            Thread.Sleep(600);
        }
        return failures;
    }
}
