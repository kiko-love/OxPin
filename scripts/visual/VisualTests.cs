using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Windows.Forms;
using System.IO;

class VisualTests {
    [STAThread] static int Main(string[] args){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v050" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.VisualCases();
    }
}
partial class DesktopLab {
    static void Caption(Graphics g, string text, int x, int y, int size, string color, bool bold=false) {
        using(var font=new Font("Segoe UI",size,bold ? FontStyle.Bold : FontStyle.Regular,GraphicsUnit.Pixel))
        using(var ink=new SolidBrush(ColorTranslator.FromHtml(color))) g.DrawString(text,font,ink,x,y);
    }
    // Fixed report region matches the shared 551 x 341 drag fixture.
    static Bitmap Report() {
        var image=new Bitmap(sw,sh);
        const string ink="#182E4C", muted="#62718A", blue="#235EC9";
        using(var g=Graphics.FromImage(image))
        using(var bars=new SolidBrush(ColorTranslator.FromHtml("#4E87E6")))
        using(var track=new SolidBrush(ColorTranslator.FromHtml("#E6EFFB"))){
            g.Clear(ColorTranslator.FromHtml("#EFF3F9"));
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            g.FillRectangle(Brushes.White,0,0,sw,64);
            Caption(g,"Atlas",80,14,24,ink,true);
            Caption(g,"Reports",200,22,15,blue,true);
            Caption(g,"Projects          Team",306,22,15,muted);
            Caption(g,"Workspace   /   Design",sw-246,22,14,muted);
            g.FillRectangle(bars,202,61,58,3);
            g.FillRectangle(Brushes.White,85,115,551,341);
            Caption(g,"Product overview",116,140,29,ink,true);
            Caption(g,"Active users by platform",118,193,18,muted);
            string[] labels={"Desktop","Mobile","Web"};
            int[] values={82,64,45};
            for(int i=0;i<labels.Length;i++){
                int y=252+59*i;
                Caption(g,labels[i],118,y-6,18,ink,true);
                g.FillRectangle(track,227,y,292,14);
                g.FillRectangle(bars,227,y,values[i]*3,14);
                Caption(g,values[i]+"%",548,y-6,18,ink,true);
            }
            g.FillRectangle(Brushes.White,660,115,sw-745,341);
            Caption(g,"This quarter",686,146,20,ink,true);
            Caption(g,"28,459",683,200,38,blue,true);
            Caption(g,"Weekly visitors",687,258,17,muted);
            Caption(g,"+18.6%",687,336,24,"#137F6B",true);
            Caption(g,"vs. last quarter",687,382,16,muted);
            g.FillRectangle(Brushes.White,85,532,sw-170,130);
            Caption(g,"Activity",116,553,19,ink,true);
            Caption(g,"The weekly team report is ready to review.",116,600,17,muted);
        }
        return image;
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")]
    static extern bool ShowWindowAsync(IntPtr window, int cmd);
    // The hidden process startup flag also hides the initial --settings window.
    static void ShowSettings() {
        EnumWindows(delegate(IntPtr hwnd,IntPtr unused) {
            Rect r;
            if(IsApp(hwnd) && GetWindowRect(hwnd,out r) && Math.Abs(r.R-r.L-906)<26 && Math.Abs(r.B-r.T-634)<26) {
                ShowWindowAsync(hwnd,5);
                return false;
            }
            return true;
        },IntPtr.Zero);
        Thread.Sleep(480);
    }
    static void Shot(string id) {
        Thread.Sleep(550);
        if(!IsApp(GetForegroundWindow()))throw new Exception("Missing foreground window: "+id);
        Snapshot("visual-"+id);
        Console.WriteLine("Captured "+id);
    }
    static void BeginCapture() {
        SetCursorPos(20,140); MouseClick(2,4); Thread.Sleep(320);
        SelectArea(); SetCursorPos(sw-45,sh-110);
    }
    static void CheckCopyButton(Bitmap report) {
        // Locate the primary button on the selected report, not a fixed x
        // coordinate. A wrapped or off-screen action fails the hit test.
        int left=sw,right=0;
        using(var strip=Grab(0,490,sw,1)){
            for(int x=sw/2;x<sw;x++){
                var p=strip.GetPixel(x,0);
                if(p.R>240 && p.G>115 && p.G<190 && p.B<100) {
                    left=Math.Min(left,x); right=x;
                }
            }
        }
        if(right-left<38 || right-left>90)throw new Exception("Missing primary copy button");
        uint seq=GetClipboardSequenceNumber();
        SetCursorPos((left+right)/2,490);Thread.Sleep(120);MouseClick(2,4);
        var timer=Stopwatch.StartNew();
        while(timer.ElapsedMilliseconds<3500) {
            using(var result=ReadImage(seq)){
                if(result!=null) {
                    using(var expected=report.Clone(new Rectangle(85,115,551,341),PixelFormat.Format32bppArgb)){
                        if(result.Size!=expected.Size || CountDiff(Pixels(result),Pixels(expected))!=0)
                            throw new Exception("Toolbar copy changed source pixels");
                    }
                    Console.WriteLine("Mouse copy verified: 551x341, 0 changed pixels");
                    return;
                }
            }
            Thread.Sleep(40);
        }
        throw new Exception("Mouse copy timed out");
    }
    internal static int VisualCases() {
        SetProcessDPIAware(); sw=Screen.PrimaryScreen.Bounds.Width; sh=Screen.PrimaryScreen.Bounds.Height;
        if(sw<960 || sh<690)throw new Exception("Insufficient screen size");
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin"; comparison=false;
        var report=Report();
        form.Invoke((Action)delegate{
            var canvas=new PictureBox{Image=report,Dock=DockStyle.Fill};
            form.Controls.Add(canvas);canvas.BringToFront();canvas.Refresh();
        });
        try {
            ShowSettings();StudioFocus(true);SetCursorPos(sw-45,sh-110);Shot("settings");
            Rect settings;
            if(!GetWindowRect(GetForegroundWindow(),out settings))throw new Exception("No settings");
            SetCursorPos(settings.L+90,settings.T+218);Thread.Sleep(220);MouseClick(2,4);
            SetCursorPos(sw-40,sh-100);Shot("appearance");
            Key(18,false);Tap(115);Key(18,true);Thread.Sleep(600);
            BeginCapture();Shot("selection");
            CheckCopyButton(report);
            BeginCapture();
            // The fixed-size 100% desktop puts the OCR label just after Undo/Redo.
            SetCursorPos(541,490);Thread.Sleep(160);MouseClick(2,4);
            SetCursorPos(sw-40,sh-100);Thread.Sleep(3800);Shot("ocr");
            Tap(27);Thread.Sleep(350);
            if(!Overlay())throw new Exception("OCR did not return to capture");
            Tap(79);Thread.Sleep(1100);StudioFocus(true);Shot("export");Tap(27);
            BeginCapture();Tap(76);Thread.Sleep(3300);StudioFocus(true);Shot("text");
            Key(17,false);Tap(13);Key(17,true);Thread.Sleep(500);
            var result=Clipboard.GetText();
            foreach(string token in new[]{"Desktop","Mobile","Web","82","64","45"})
                if(!result.Contains(token))throw new Exception("Chart result missing "+token);
            Console.WriteLine("Verified all chart labels and values");
            Tap(50);Shot("table");Tap(53);Shot("assistant");Tap(54);Shot("setup");
            Tap(55);Shot("custom");
            Tap(27);Thread.Sleep(400);
            BeginCapture();Tap(80);Thread.Sleep(1200);StudioFocus(false);
            // Move the source document away so the floating copy is unambiguous.
            form.Invoke((Action)delegate{
                using(var g=Graphics.FromImage(report))g.FillRectangle(Brushes.White,85,115,551,341);
                form.Refresh();
            });
            Rect pin;
            if(!GetWindowRect(GetForegroundWindow(),out pin))throw new Exception("Pin not found");
            SetCursorPos(pin.L+86,pin.T+76);Shot("pin");
            return 0;
        } finally {form.BeginInvoke((Action)delegate{form.Close();});}
    }
}
