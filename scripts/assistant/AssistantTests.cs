using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Windows.Forms;
using System.IO;

class AssistantTests {
    [STAThread] static int Main(string[] args){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v050" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.AssistantCases(args[0]);
    }
}
partial class DesktopLab {
    static void Ctrl(byte key){Key(17,false);Thread.Sleep(40);Tap(key);Key(17,true);Thread.Sleep(210);}
    static void Proof(string id){Thread.Sleep(240);Snapshot("assist-"+id);}
    static bool Received(string name){
        return File.Exists("received.txt") && File.ReadAllText("received.txt").Contains(name);
    }
    static void Marker(string text){
        form.Invoke((Action)delegate{Clipboard.SetText(text);});
    }
    static Color Paper(int x,int y){
        int grain=(x*7+y*5)%7;
        double u=(x+0.6*y)/752;
        double wave=Math.Sin((x+y*0.6)/30);
        return Color.FromArgb((int)(171+u*69+wave*11)+grain,(int)(212+u*22+wave*6)+grain,
            (int)(243-u*29-wave*5)+grain);
    }
    static Bitmap DocumentCard(bool personal, bool texture=false) {
        var img=new Bitmap(551,341);
        if(texture){
            for(int y=0;y<img.Height;y++)for(int x=0;x<img.Width;x++)img.SetPixel(x,y,Paper(x,y));
        }
        using(var g=Graphics.FromImage(img))
        using(var head=new Font("Segoe UI",29,FontStyle.Bold,GraphicsUnit.Pixel))
        using(var f=new Font("Segoe UI",21,FontStyle.Regular,GraphicsUnit.Pixel)){
            if(!texture)g.Clear(Color.White);
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            g.DrawString("Quarterly Report",head,Brushes.MidnightBlue,34,48);
            g.DrawString("Team feedback",f,Brushes.DarkSlateGray,34,129);
            g.DrawString(personal?"demo@example.org":"Review the work plan",f,Brushes.DarkSlateGray,34,184);
        }
        return img;
    }
    static void OpenAssistant(byte hotkey){
        SelectArea();Tap(hotkey);Thread.Sleep(1100);
        StudioFocus(true);Thread.Sleep(3200);
    }
    internal static int AssistantCases(string mode){
        SetProcessDPIAware();sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin";comparison=false;
        bool textured=mode=="texture" || mode=="reference";
        var card=DocumentCard(mode=="privacy",textured);
        form.Invoke((Action)delegate{
            var box=new PictureBox{Image=card,Bounds=new Rectangle(85,115,551,341)};
            form.Controls.Add(box);box.BringToFront();box.Refresh();
        });
        try{
            if(mode=="privacy"){
                OpenAssistant(68);Proof("privacy");
                uint seq=GetClipboardSequenceNumber();Ctrl(13);Thread.Sleep(650);
                using(var img=ReadImage(seq)){
                    if(img==null || img.Width!=551 || img.Height!=341)throw new Exception("No full mask copy");
                    int count=0,bad=0;
                    for(int y=0;y<img.Height;y++)for(int x=0;x<img.Width;x++){
                        Color pixel=img.GetPixel(x,y);
                        if(pixel.ToArgb()==card.GetPixel(x,y).ToArgb())continue;
                        if(y<160||pixel.R!=24||pixel.G!=32||pixel.B!=45)bad++;
                        count++;
                    }
                    Console.WriteLine("PRIVACY changed={0} unexpected={1}",count,bad);
                    if(count<1500||bad!=0)throw new Exception("Unexpected redaction area");
                }
                return 0;
            }
            bool real=mode=="real";
            if(mode=="actions"||real){
                OpenAssistant(89); Proof(real?"local":"actions");
                Tap(54); Proof("models");
                if(!real){
                    Ctrl(13);
                    if(Received("probe"))throw new Exception("Probe sent before approval");
                    Ctrl(13);Thread.Sleep(950);
                    if(!Received("probe"))throw new Exception("Missing model connection probe");
                }
                Tap(55);Proof("custom");
                Tap(53);
                if(!real){
                    Marker("untouched");
                    Ctrl(52);Ctrl(13);Ctrl(13);Thread.Sleep(850);Proof("rejected");
                    if(!Received("rejected") || Clipboard.GetText()!="untouched")throw new Exception("Error handling");
                    Ctrl(50);Ctrl(13);Ctrl(13);Thread.Sleep(310);
                    if(!Received("started"))throw new Exception("Expected in-flight slow request");
                    Tap(27);Thread.Sleep(420);
                    if(!IsApp(GetForegroundWindow()))throw new Exception("Cancellation unexpectedly closed the panel");
                }
                Ctrl(49);Ctrl(13);Proof("action-review");
                if(Received("action"))throw new Exception("Sent before approval");
                Ctrl(13);Thread.Sleep(real?19000:1750);Proof(real?"local-answer":"answer");
                Marker("clipboard-not-changed");Ctrl(67);Thread.Sleep(440);
                string answer=Clipboard.GetText();
                if(real){
                    Console.WriteLine("LOCAL model answer={0}",answer.Substring(0,Math.Min(170,answer.Length)).Replace("\n"," "));
                    if(string.IsNullOrEmpty(answer)||answer=="clipboard-not-changed"||!System.Text.RegularExpressions.Regex.IsMatch(answer,"[一-龥]{2}"))throw new Exception("No local answer");
                }else{
                    if(answer!="已完成 · REV-804")throw new Exception("Unexpected streamed answer");
                    Thread.Sleep(9000);
                    if(Clipboard.GetText()!=answer)throw new Exception("Late overwrite");
                    Ctrl(67);if(Clipboard.GetText()!=answer)throw new Exception("Stale answer became active");
                    if(!Received("slow"))throw new Exception("Delayed fixture never completed");
                    Console.WriteLine("ACTION exact, held request, cancellation and explicit copy verified");
                    Ctrl(51);Ctrl(13);Proof("image-review");
                    if(Received("vision"))throw new Exception("Image sent before approval");
                    Ctrl(13);Thread.Sleep(1400);Ctrl(67);
                    if(!Received("vision")||Clipboard.GetText()!="VISION-551")throw new Exception("Native image route failed");
                    Console.WriteLine("VISION original PNG checked, no prior messages, native protocol verified");
                }
                if(!real)return 0;
                Tap(52);
            }else OpenAssistant(70);
            Proof("original");Ctrl(13);Proof("review");
            if(Received("translation"))throw new Exception("sent before user approval");
            if(!real){Tap(27);Thread.Sleep(450);if(Received("translation"))throw new Exception("cancel failed");Ctrl(13);}
            Ctrl(13);Thread.Sleep(real?27500:1700);
            Proof(real?"local-translation":"translated");
            if(textured){Key(32,false);Proof("compare");Key(32,true);Thread.Sleep(250);}
            uint old=GetClipboardSequenceNumber();
            if(mode=="texture")Ctrl(67);else Tap(80);
            Thread.Sleep(550);
            using(var img=ReadImage(old)){
                if(img==null||img.Width!=551||img.Height!=341)throw new Exception("No translated bitmap");
                int count=0,outside=0;
                for(int y=0;y<img.Height;y++)for(int x=0;x<img.Width;x++){
                    if(img.GetPixel(x,y).ToArgb()==card.GetPixel(x,y).ToArgb())continue;
                    count++;
                    if(x<24 || x>420 || y<32 || y>235)outside++;
                }
                Console.WriteLine("TRANSLATION changed={0} outside={1}",count,outside);
                if(count<120||outside!=0)throw new Exception("Unrelated pixels affected or missing text");
                if(textured){
                    // The shorter Chinese heading leaves the second half of
                    // the original title clear. Compare to the unlettered art.
                    long residual=0, source=0, flat=0;
                    int channels=0, clean=0, unchanged=0;
                    for(int y=49;y<92;y++)for(int x=181;x<270;x++){
                        Color expected=Paper(x,y), curr=img.GetPixel(x,y), orig=card.GetPixel(x,y);
                        residual+=Error(curr,expected);
                        source+=Error(orig,expected);
                        flat+=Error(Paper(135,68),expected);
                        channels+=3;
                        if(orig.ToArgb()==expected.ToArgb()){
                            clean++;
                            if(curr.ToArgb()==expected.ToArgb())unchanged++;
                        }
                    }
                    Console.WriteLine("TEXTURE {0} err={1:F3} source={2:F3} flat={3:F3} identical={4}/{5}",
                        mode,(double)residual/channels,(double)source/channels,(double)flat/channels,unchanged,clean);
                    if(source<channels*10 || residual>=source)throw new Exception("Missing representative source or translated heading");
                    if(mode=="texture" && (residual>channels*4 || unchanged*10<clean*8))throw new Exception("Texture damage");
                    return 0;
                }
            }
            if(real)return 0;
            Tap(49);Proof("text");Tap(50);Proof("table");Ctrl(13);Thread.Sleep(1700);
            if(Directory.GetFiles(Environment.GetEnvironmentVariable("LAB_EXPORT"),"*.xlsx").Length!=1)
                throw new Exception("Missing Excel workbook");
            Console.WriteLine("SHEET created");
            return 0;
        }catch(Exception ex){Console.WriteLine(ex);Proof("problem");return 1;}
    }
    static int Error(Color a,Color b){return Math.Abs(a.R-b.R)+Math.Abs(a.G-b.G)+Math.Abs(a.B-b.B);}
}
