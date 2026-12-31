// A disposable Windows runner owns both the UI fixture and the input stream.
// Do not run this benchmark on a personal or self-hosted machine.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.IO;
using System.Collections.Generic;

partial class DesktopLab {
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern void keybd_event(byte key,byte scan,int flags,UIntPtr extra);
    [DllImport("user32.dll")] static extern void mouse_event(int type,int x,int y,int data,UIntPtr extra);
    [DllImport("user32.dll")] static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")] static extern bool IsClipboardFormatAvailable(uint format);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out int pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd,out Rect rect);
    delegate bool Callback(IntPtr h, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr p);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int L,T,R,B; }
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint period);
    [DllImport("winmm.dll")] static extern uint timeEndPeriod(uint period);
    static Form form;
    static bool comparison;
    static string name;
    static int sw,sh;
    static readonly ManualResetEvent shown=new ManualResetEvent(false);
    static void Fixture(){
        Application.EnableVisualStyles();
        form=new Form {FormBorderStyle=FormBorderStyle.None, StartPosition=FormStartPosition.Manual,
            Bounds=Screen.PrimaryScreen.Bounds,Text="Capture test fixture",BackColor=Color.FromArgb(229,238,249),AutoScaleMode=AutoScaleMode.None};
        form.Controls.Add(new Label {Bounds=new Rectangle(90,60,500,54), Font=new Font("Segoe UI",21), Text="Quarterly release checklist"});
        for(int i=0;i<6;i++){
            form.Controls.Add(new Button {Name="task"+i, Text="Review item "+(i+1), FlatStyle=FlatStyle.System,
                Bounds=new Rectangle(130+i%2*300,140+i/2*110,170,80), TabStop=false});
        }
        form.Controls.Add(new TextBox {Bounds=new Rectangle(130,490,470,30), Text="Test build 2026.12", ReadOnly=true});
        form.Controls.Add(new Panel {Bounds=new Rectangle(94,110,16,329),BackColor=Color.FromArgb(56,92,187)});
        form.Shown+=delegate {form.Activate(); shown.Set();};
        Application.Run(form);
    }
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint mapType);
    static void Key(byte k,bool up){keybd_event(k,(byte)MapVirtualKey(k,0),up?2:0,UIntPtr.Zero);}
    static void Checkpoint(string stage) {
        if(name==null)return;
        using(var image=Grab(50,40,720,505))image.Save("fixture-"+name+"-"+stage+".png",ImageFormat.Png);
        Console.WriteLine("CHECK {0} visible={1} focused={2}",stage,Overlay(),IsApp(GetForegroundWindow()));
    }
    static Stopwatch Trigger(){
        bool ctrl=name=="PixPin";
        byte key=ctrl?(byte)49:(comparison && name=="OxPin"?(byte)120:(byte)112);
        if(ctrl){Key(17,false);Thread.Sleep(20);}
        Stopwatch start=Stopwatch.StartNew();
        Key(key,false);Thread.Sleep(12);Key(key,true);
        if(ctrl)Key(17,true);
        return start;
    }
    static void Click(bool drag){
        if(drag){SetCursorPos(85,115);Thread.Sleep(30);}
        mouse_event(2,0,0,0,UIntPtr.Zero);
        Thread.Sleep(15);
        if(drag)for(int i=1;i<=5;i++){SetCursorPos(85+i*110,115+i*68);Thread.Sleep(12);}
        mouse_event(4,0,0,0,UIntPtr.Zero);
    }
    static void MouseClick(int down,int up) {
        mouse_event(down,0,0,0,UIntPtr.Zero);Thread.Sleep(12);
        mouse_event(up,0,0,0,UIntPtr.Zero);
    }
    static Stopwatch CopyTrigger() {
        MouseClick(2,4);
        Thread.Sleep(42);
        Stopwatch latency=Stopwatch.StartNew();
        MouseClick(2,4);
        return latency;
    }
    static bool IsApp(IntPtr hwnd) {
        int pid;GetWindowThreadProcessId(hwnd,out pid);
        try {using(var proc=Process.GetProcessById(pid))return proc.ProcessName.Equals(name,StringComparison.OrdinalIgnoreCase);}
        catch(ArgumentException){return false;}
    }
    static bool Overlay() {
        bool visible=false;
        EnumWindows(delegate(IntPtr h, IntPtr p){
            Rect r;
            if(IsWindowVisible(h) && GetWindowRect(h,out r) && r.R-r.L>=sw*0.9 && r.B-r.T>=sh*0.9 && IsApp(h)){
                visible=true;return false;
            }
            return true;
        },IntPtr.Zero);
        return visible;
    }
    static Bitmap Grab(int x,int y,int w,int h){
        var bmp=new Bitmap(w,h,PixelFormat.Format32bppRgb);
        using(var g=Graphics.FromImage(bmp))g.CopyFromScreen(x,y,0,0,bmp.Size);
        return bmp;
    }
    static int[] Pixels(Bitmap bmp) {
        int[] data=new int[bmp.Width*bmp.Height];
        var bits=bmp.LockBits(new Rectangle(0,0,bmp.Width,bmp.Height),ImageLockMode.ReadOnly,PixelFormat.Format32bppRgb);
        try{Marshal.Copy(bits.Scan0,data,0,data.Length);}finally{bmp.UnlockBits(bits);}
        return data;
    }
    // Sample a fixed rectangle containing the two buttons and the magnifier.
    static int[] View(){using(var img=Grab(90,96,555,214))return Pixels(img);}
    static int CountDiff(int[] a,int[] b){
        int n=Math.Abs(a.Length-b.Length);
        for(int i=0;i<Math.Min(a.Length,b.Length);i++)if(((a[i]^b[i])&0xffffff)!=0)n++;
        return n;
    }
    static double Time(Stopwatch t){return Math.Round(t.Elapsed.TotalMilliseconds,2);}
    static double VisibleChange(Stopwatch timer,int[] prev,bool initial){
        int limit=initial?2000:700;
        while(timer.ElapsedMilliseconds<limit){
            if(!initial || Overlay()){
                int[] now=View();
                // Suppress a blank or unpainted swap chain and cursor-size noise.
                int marker=now[60*555+10];
                int blue=marker&255, red=(marker>>16)&255;
                if(blue>red+30 && CountDiff(prev,now)>120)return Time(timer);
            }
            Thread.Sleep(2);
        }
        return -1;
    }
    static void Focus(){
        form.Invoke((Action)delegate {form.BringToFront();form.Activate();SetForegroundWindow(form.Handle);});
        SetCursorPos(210,178);
        Thread.Sleep(180);
        if(!form.InvokeRequired || GetForegroundWindow()!=(IntPtr)form.Invoke((Func<IntPtr>)(()=>form.Handle)))
            throw new Exception("Fixture did not take focus");
    }
    static Bitmap ReadImage(uint seq){
        if(GetClipboardSequenceNumber()==seq || !IsClipboardFormatAvailable(8) && !IsClipboardFormatAvailable(17) && !IsClipboardFormatAvailable(2))return null;
        try {using(var img=Clipboard.GetImage())return img==null?null:new Bitmap(img);}
        catch(ExternalException){return null;}
        catch(ArgumentException){return null;}
    }
    static void Measure(int index,string mode){
        Focus();
        bool drag=mode=="drag";
        bool cancel=mode=="cancel";
        bool stationary=mode=="stationary";
        int bx=drag?85:(stationary?130:430),by=drag?115:140,bw=drag?550:170,bh=drag?340:80;
        int[] expected, inclusive;
        using(var golden=Grab(bx,by,bw+1,bh+1))inclusive=Pixels(golden);
        using(var golden=Grab(bx,by,bw,bh))expected=Pixels(golden);
        int[] before=View();
        Stopwatch timer=Trigger();
        double open=VisibleChange(timer,before,true);
        double move=-1,copy=-1,total=-1;
        int width=0,height=0,errors=-1;
        if(index==0){Thread.Sleep(500);Checkpoint("open");}
        if(open>0){
            if(cancel){
                Stopwatch close=Stopwatch.StartNew();
                MouseClick(8,16);
                while(Overlay() && close.ElapsedMilliseconds<1500)Thread.Sleep(2);
                if(!Overlay())total=Time(close);
            }else{
                if(!drag && !stationary){
                    Thread.Sleep(170);
                    // Approach the second button in small steps, then cross its left edge.
                    // Teleporting to the exact same point repeatedly confounds some tools.
                    for(int p=1;p<=6;p++){SetCursorPos(210+35*p,178+p);Thread.Sleep(18);}
                    Thread.Sleep(100);
                    int[] first=View();
                    Stopwatch hover=Stopwatch.StartNew();
                    for(int p=1;p<=4;p++){SetCursorPos(420+20*p+index%5,184-p);Thread.Sleep(11);}
                    move=VisibleChange(hover,first,false);
                    Thread.Sleep(220);
                }
                Thread.Sleep(stationary?32:85);
                Click(drag);
                Thread.Sleep(drag?65:135);
                if(index==0)Checkpoint("select");
                if(drag){SetCursorPos(322,262);Thread.Sleep(45);}
                else Thread.Sleep(550);
                uint old=GetClipboardSequenceNumber();
                Stopwatch latency=CopyTrigger();
                while(latency.ElapsedMilliseconds<2200){
                    using(var image=ReadImage(old)){
                        if(image!=null){
                            copy=Time(latency);total=Time(timer);
                            width=image.Width;height=image.Height;
                            if(width==bw && height==bh)errors=CountDiff(expected,Pixels(image));
                            else if(drag && width==bw+1 && height==bh+1)errors=CountDiff(inclusive,Pixels(image));
                            break;
                        }
                    }
                    Thread.Sleep(2);
                }
            }
        }
        Console.WriteLine("SAMPLE {0},{1},{2},{3},{4},{5},{6},{7},{8},{9}",name,index,mode,open,move,copy,total,width,height,errors);
        if(index==0)Checkpoint("finish");
        if(open<0 || (!cancel && copy<0))Console.WriteLine("DIAG overlay={0} foreground={1} dib={2}",Overlay(),IsApp(GetForegroundWindow()),IsClipboardFormatAvailable(8));
        for(int i=0;i<3 && Overlay();i++){MouseClick(8,16);Thread.Sleep(160);}
        Thread.Sleep(450);
    }
    [STAThread] static int Main(string[] args) {
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" || Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" || Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v030" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        SetProcessDPIAware();
        sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        Console.WriteLine("Desktop {0}x{1}, session {2}",sw,sh,Process.GetCurrentProcess().SessionId);
        if(sw<760 || sh<560)return 91;
        if(args[0]=="scenes")return Scenes(args[1],new IntPtr(long.Parse(args[2])));
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        if(args[0]=="fixture"){Thread.Sleep(600000);return 0;}
        name=args[0];
        if(name=="Studio")return Studio();
        if(name=="Quick")return Quick();
        int n=int.Parse(args[1]);
        Focus();
        using(var img=Grab(97,130,8,8))if(img.GetPixel(1,1).ToArgb()!=Color.FromArgb(56,92,187).ToArgb())throw new Exception("Desktop pixel self-test failed");
        Console.WriteLine("app,index,mode,open,hover,copy,total,width,height,different");
        comparison=name=="Compare";
        string[] tools=comparison?new[]{"Snipaste","OxPin","PixPin"}:new[]{name};
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try {
            foreach(string app in tools){name=app;Measure(0,"drag");}
            string plan=Environment.GetEnvironmentVariable("LAB_MODES");
            string[] modes=plan=="drag"?new[]{"drag"}:plan=="actions"?new[]{"snap","stationary","cancel"}:new[]{"drag","snap","stationary","cancel"};
            foreach(string mode in modes){
                int rounds=mode=="drag"?n:(mode=="snap"?Math.Max(3,n/2):Math.Max(2,n/4));
                for(int i=1;i<=rounds;i++)
                    for(int j=0;j<tools.Length;j++){
                        name=tools[(i+j)%tools.Length];
                        Measure(i,mode);
                    }
            }
        } finally {timeEndPeriod(1);}
        return 0;
    }
}
