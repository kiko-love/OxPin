// Shares the existing input and pixel probes. Only the test entry point changes.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;

class WindowTests {
    [STAThread] static int Main(string[] args) {
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v030" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.Exercise(args);
    }
}
partial class DesktopLab {
    const int PageWidth=551, PageHeight=881, ViewHeight=341;
    static void WriteDocument(string path) {
        using(var image=new Bitmap(PageWidth,PageHeight,PixelFormat.Format24bppRgb))
        using(var g=Graphics.FromImage(image))
        using(var font=new Font("Segoe UI",15,FontStyle.Regular,GraphicsUnit.Pixel)){
            g.Clear(Color.White);
            for(int y=0;y<PageHeight;y++){
                using(var line=new SolidBrush(Color.FromArgb(30+y%173,30+y%211,30+y%157)))
                    g.FillRectangle(line,0,y,29,1);
            }
            for(int y=5;y<PageHeight;y+=32) {
                g.DrawString("Section "+y+"     /     Q4   ·    Review session  "+(10232+y),font,Brushes.DarkSlateBlue,54,y);
                g.DrawLine(Pens.LightSteelBlue,42,y+24,524,y+24);
            }
            using(var marker=new SolidBrush(Color.FromArgb(241,17,139)))g.FillRectangle(marker,0,0,9,3);
            image.Save(path,ImageFormat.Png);
        }
    }
    static int ChromeScroll(string path) {
        int x=-1,y=-1;
        using(var screen=Grab(0,0,sw,sh)){
            var rgb=Pixels(screen);
            for(int k=0;k<rgb.Length-9;k++)if((rgb[k]&0xffffff)==0xf1118b && (rgb[k+8]&0xffffff)==0xf1118b){
                x=k%sw;y=k/sw;break;
            }
        }
        if(x<0 || y<0)throw new Exception("Missing Chrome document marker");
        using(var source=new Bitmap(path))
        using(var expected=source.Clone(new Rectangle(0,0,PageWidth,ViewHeight),PixelFormat.Format32bppRgb))
        using(var first=Grab(x,y,PageWidth,ViewHeight)){
            if(CountDiff(Pixels(first),Pixels(expected))!=0)throw new Exception("Chrome page pixels differ before capture");
            SetCursorPos(x,y);Thread.Sleep(350);
            Trigger();Thread.Sleep(620);
            if(!Overlay())throw new Exception("Cannot start Chrome selection");
            mouse_event(2,0,0,0,UIntPtr.Zero);
            for(int i=1;i<=10;i++){Thread.Sleep(18);SetCursorPos(x+55*i,y+34*i);}
            Thread.Sleep(35);mouse_event(4,0,0,0,UIntPtr.Zero);Thread.Sleep(400);
            Tap(74);Thread.Sleep(950);StudioFocus(false);
            Tap(65);Thread.Sleep(5200);
            Snapshot("chrome-auto");
            uint seq=GetClipboardSequenceNumber();Tap(67);
            var wait=Stopwatch.StartNew();
            while(wait.ElapsedMilliseconds<3800){
                using(var copy=ReadImage(seq)){
                    if(copy!=null){
                        int diff=CountDiff(Pixels(copy),Pixels(source));
                        Console.WriteLine("BROWSER-LONG size={0}x{1} diff={2}",copy.Width,copy.Height,diff);
                        return copy.Width==PageWidth&&copy.Height==PageHeight&&diff==0?0:1;
                    }
                }
                Thread.Sleep(22);
            }
            throw new Exception("Missing scroll result");
        }
    }
    public static int Exercise(string[] args){
        SetProcessDPIAware();
        sw=System.Windows.Forms.Screen.PrimaryScreen.Bounds.Width;
        sh=System.Windows.Forms.Screen.PrimaryScreen.Bounds.Height;
        if(args[0]=="render"){WriteDocument(args[1]);return 0;}
        comparison=true;
        name="OxPin";
        var hwnd=new IntPtr(long.Parse(args[1]));
        SetForegroundWindow(hwnd);Thread.Sleep(900);
        if(GetForegroundWindow()!=hwnd)throw new Exception("Fixture lost foreground");
        if(args[0]=="scroll")return ChromeScroll(args[2]);
        int shift=int.Parse(args[2]);
        Rectangle box=args[0]=="chrome"?PageButton(shift):Header(hwnd);
        string[] apps={"OxPin","Snipaste","PixPin"};
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try {
            for(int i=0;i<=25;i++){
                for(int j=0;j<apps.Length;j++){
                    name=apps[(shift+i+j)%apps.Length];
                    Scene(args[0]+"-"+shift,hwnd,box,i,(i+shift)%2==0?90:520);
                }
            }
        }finally{timeEndPeriod(1);}
        return 0;
    }
}
