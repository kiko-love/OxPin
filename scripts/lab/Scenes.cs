// Additional end-to-end checks on synthetic content in normal application windows.
// Only called after the hosted-runner guard in DesktopLab.Main.
using System;
using System.Drawing;
using System.Diagnostics;
using System.Threading;
using System.Windows.Automation;

partial class DesktopLab {
    static Rectangle Header(IntPtr hwnd) {
        var root=AutomationElement.FromHandle(hwnd);
        // In the Windows 11 shell a column can be a UIColumnHeader button,
        // a HeaderItem, or a shell element named after the corresponding field.
        Rectangle column=Rectangle.Empty, file=Rectangle.Empty, command=Rectangle.Empty;
        foreach(AutomationElement e in root.FindAll(TreeScope.Descendants,Condition.TrueCondition)){
            var c=e.Current;
            var r=c.BoundingRectangle;
            if(c.IsOffscreen || r.IsEmpty || r.Width<32 || r.Height<14 || r.X<=0 || r.Y<=0 || r.Right>sw || r.Bottom>sh)continue;
            var box=new Rectangle((int)r.Left,(int)r.Top,(int)r.Width,(int)r.Height);
            bool isHeader=c.ControlType==ControlType.HeaderItem || c.ClassName=="UIColumnHeader" ||
                c.Name=="Name" || c.Name=="Date modified" || c.AutomationId=="System.ItemNameDisplay" && !c.Name.StartsWith("report-");
            if(isHeader && r.Width>=64 && r.Height<=52 && column.IsEmpty)column=box;
            if(c.Name.StartsWith("report-") && r.Width>=70 && r.Height<=42 &&
                (file.IsEmpty || file.Width>box.Width))file=box;
            if(c.ControlType==ControlType.Button && r.Width>=40 && r.Height<=54 && r.Top>=root.Current.BoundingRectangle.Top+40 && command.IsEmpty)command=box;
        }
        if(!column.IsEmpty){Console.WriteLine("Reference: column header");return column;}
        if(!file.IsEmpty){Console.WriteLine("Reference: report file");return file;}
        if(!command.IsEmpty){Console.WriteLine("Reference: toolbar button");return command;}
        throw new Exception("No visible reference control");
    }
    static Rectangle PageButton(int profile){
        // Detect the CSS rectangle independently of Chromium's accessibility state.
        using(var bmp=Grab(0,0,sw,sh)){
            int[] data=Pixels(bmp);
            int l=sw,t=sh,r=0,b=0;
            for(int i=0;i<data.Length;i++)if((data[i]&0xffffff)==0x1362b7+profile){
                l=Math.Min(l,i%sw);r=Math.Max(r,i%sw);
                t=Math.Min(t,i/sw);b=Math.Max(b,i/sw);
            }
            if(r-l!=199 || b-t!=89)throw new Exception("Cannot locate the CSS button");
            return Rectangle.FromLTRB(l,t,r+1,b+1);
        }
    }
    static void Scene(string scene,IntPtr hwnd,Rectangle box,int index,int pause){
        if(GetForegroundWindow()!=hwnd){SetForegroundWindow(hwnd);Thread.Sleep(500);}
        if(GetForegroundWindow()!=hwnd)throw new Exception("Fixture lost foreground");
        SetCursorPos(box.Left+box.Width*3/4,box.Top+box.Height/2);
        Thread.Sleep(320);
        int[] before;
        using(var golden=Grab(box.X,box.Y,box.Width,box.Height))before=Pixels(golden);
        Stopwatch timer=Trigger();
        while(!Overlay() && timer.ElapsedMilliseconds<2000)Thread.Sleep(2);
        double open=-1,total=-1;
        int w=0,h=0,diff=-1;
        if(Overlay()){
            open=Time(timer);
            Thread.Sleep(pause);
            if(Overlay()){
                Click(false);
                Thread.Sleep(720);
                if(Overlay()){
                    uint seq=GetClipboardSequenceNumber();
                    var copy=CopyTrigger();
                    while(copy.ElapsedMilliseconds<1800){
                        using(var image=ReadImage(seq)){
                            if(image!=null){
                                total=Time(timer);w=image.Width;h=image.Height;
                                if(w==box.Width && h==box.Height)diff=CountDiff(before,Pixels(image));
                                break;
                            }
                        }
                        Thread.Sleep(3);
                    }
                }
            }
        }
        Console.WriteLine("SCENE {0},{1},{2},{3},{4},{5},{6},{7},{8},{9},{10}",scene,name,index,pause,box.Width,box.Height,w,h,diff,open,total);
        for(int i=0;i<3 && Overlay();i++){MouseClick(8,16);Thread.Sleep(200);}
        Thread.Sleep(420);
    }
    // Read actual painted pixels, independently of the window and UIA timers.
    // Check all four edges to reject the magnifier, a parent and blank frames.
    static bool OutlinePainted(Rectangle box) {
        int w=box.Width+4,h=box.Height+4;
        int[] pixels;
        using(var bmp=Grab(box.X-2,box.Y-2,w,h))pixels=Pixels(bmp);
        int[] hits=new int[4];
        for(int x=2;x<w-2;x++){
            if(SnapColor(pixels[w+x]))hits[0]++;
            if(SnapColor(pixels[(h-2)*w+x]))hits[1]++;
        }
        for(int y=2;y<h-2;y++){
            if(SnapColor(pixels[y*w+1]))hits[2]++;
            if(SnapColor(pixels[y*w+w-2]))hits[3]++;
        }
        return Math.Min(hits[0],hits[1])*5>=box.Width*4 && Math.Min(hits[2],hits[3])*5>=box.Height*4;
    }
    static bool SnapColor(int pixel) {
        return Math.Abs(((pixel>>16)&255)-39)<=3 && Math.Abs(((pixel>>8)&255)-149)<=3 && (pixel&255)>=252;
    }
    static int MeasureOutline(string scene, IntPtr hwnd, bool browser, int offset) {
        // Fixed reference from the identical 1024x768 Explorer fixture. Do not
        // touch its accessibility provider until the first hotkey is complete.
        if(sw!=1024 || sh!=768)throw new Exception("Unexpected screen for the column reference");
        var box=browser?PageButton(offset):new Rectangle(290,206,272,25);
        name="OxPin";
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try{
            for(int i=0;i<(browser?3:10);i++){
                if(GetForegroundWindow()!=hwnd)throw new Exception("Fixture is no longer active");
                SetCursorPos(box.Left+box.Width*3/4,box.Top+box.Height/2);
                Thread.Sleep(320);
                if(OutlinePainted(box))throw new Exception("Outline already present");
                var timer=Trigger();
                int samples=0;
                do {
                    samples++;
                    if(OutlinePainted(box))break;
                    if(timer.ElapsedMilliseconds>2000){
                        Checkpoint("outline-"+scene);
                        Console.WriteLine("Missing box {0} after {1} samples",box,samples);
                        if(Overlay())MouseClick(8,16);
                        throw new Exception("Missing target outline for "+scene);
                    }
                    Thread.Sleep(2);
                }while(true);
                Console.WriteLine("OUTLINE {0},{1},{2},{3}",scene,i,Time(timer),samples);
                MouseClick(8,16);
                Thread.Sleep(550);
                if(Overlay())throw new Exception("Overlay did not close");
                if(!browser && i==0 && Header(hwnd)!=box)throw new Exception("Column reference changed");
            }
        }finally{timeEndPeriod(1);}
        return 0;
    }
    static int Scenes(string scene,IntPtr hwnd){
        comparison=true;
        SetForegroundWindow(hwnd);Thread.Sleep(800);
        if(GetForegroundWindow()!=hwnd)throw new Exception("Cannot focus application fixture");
        bool browser=scene.StartsWith("chrome-");
        int offset=browser?int.Parse(scene.Substring(7)):0;
        if(Environment.GetEnvironmentVariable("OXPIN_LAB_OUTLINE")=="1")return MeasureOutline(scene,hwnd,browser,offset);
        Rectangle box=browser?PageButton(offset):Header(hwnd);
        Console.WriteLine("Target {0} {1}",scene,box);
        string[] tools={"OxPin","PixPin","Snipaste"};
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try{
            for(int i=0;i<(browser?4:10);i++)for(int j=0;j<tools.Length;j++){
                name=tools[(offset+i+j)%tools.Length];
                if(browser && i==0 && j==0)Console.WriteLine("FIRST {0} {1}",scene,name);
                Scene(scene,hwnd,box,i+1,(i%2==0)?90:520);
            }
        }finally{timeEndPeriod(1);}
        return 0;
    }
}
