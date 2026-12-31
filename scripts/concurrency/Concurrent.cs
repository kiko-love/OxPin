// This executable only runs in a dedicated GitHub-hosted Windows VM.
using System;
using System.Drawing;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Windows.Forms;

class LoadTest {
    [STAThread] static int Main(){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v050" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.ConcurrentRun();
    }
}
partial class DesktopLab {
    static void DragSamples(string state,int n) {
        // Click the exposed strip of the test window just as a user would.
        // Windows can decline a programmatic foreground change after F1.
        SetCursorPos(12,155);
        Thread.Sleep(120);MouseClick(2,4);Thread.Sleep(340);
        Console.WriteLine("LOAD {0}",state);
        for(int i=1;i<=n;i++)Measure(i,"drag");
    }
    internal static int ConcurrentRun(){
        SetProcessDPIAware();sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin";comparison=false;
        PictureBox box=null;
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try {
            Measure(0,"drag");
            // Keep the same assistant window and fixture alive in both phases.
            // Only the OCR source uses a white card. Restore the blue marker
            // required by the unchanged visible-frame test before measuring.
            using(var card=DocumentCard(false)){
                form.Invoke((Action)delegate{
                    box=new PictureBox{Image=card,Bounds=new Rectangle(85,115,551,341)};
                    form.Controls.Add(box);box.BringToFront();box.Refresh();
                });
                OpenAssistant(89);
                form.Invoke((Action)delegate{
                    form.Controls.Remove(box);box.Dispose();form.Refresh();
                });
            }
            DragSamples("idle",25);
            for(int phase=1;phase<=2;phase++) {
                StudioFocus(true);
                Ctrl(49);Ctrl(13);Ctrl(13);
                Thread.Sleep(1650);
                string file="reply-"+phase;
                if(!File.Exists(file+".start"))throw new Exception("Missing request");
                Proof("stream-"+phase);
                DragSamples("stream",25);
                if(File.Exists(file+".end"))throw new Exception("Stream ended before capture samples finished");
                File.WriteAllText(file+".stop","end");
                Thread.Sleep(1600);
                if(!File.Exists(file+".end"))throw new Exception("Stream failed");
                StudioFocus(true);
                Ctrl(67);
                var answer=Clipboard.GetText();
                Console.WriteLine("REPLY phase={0} size={1}",phase,answer.Length);
                if(!answer.EndsWith("END-"+phase)||answer.Length<600)throw new Exception("Answer lost");
            }
            DragSamples("idle",25);
            return 0;
        } catch(Exception ex){Console.WriteLine(ex);Proof("concurrent-failure");return 1;}
        finally{timeEndPeriod(1);}
    }
}
