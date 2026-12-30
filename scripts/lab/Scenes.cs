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
        var condition=new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.HeaderItem);
        foreach(AutomationElement e in root.FindAll(TreeScope.Descendants,condition)){
            var r=e.Current.BoundingRectangle;
            if(!e.Current.IsOffscreen && r.Width>=80 && r.Height>=15 && r.X>0 && r.Y>0 && r.Right<=sw && r.Bottom<=sh)
                return new Rectangle((int)r.Left,(int)r.Top,(int)r.Width,(int)r.Height);
        }
        throw new Exception("No visible Details column");
    }
    static Rectangle PageButton(){
        // Detect the CSS rectangle independently of Chromium's accessibility state.
        using(var bmp=Grab(0,0,sw,sh)){
            int[] data=Pixels(bmp);
            int l=sw,t=sh,r=0,b=0;
            for(int i=0;i<data.Length;i++)if((data[i]&0xffffff)==0x1362b7){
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
    static int Scenes(string scene,IntPtr hwnd){
        comparison=true;
        SetForegroundWindow(hwnd);Thread.Sleep(800);
        if(GetForegroundWindow()!=hwnd)throw new Exception("Cannot focus application fixture");
        Rectangle box=scene=="chrome"?PageButton():Header(hwnd);
        Console.WriteLine("Target {0} {1}",scene,box);
        string[] tools={"OxPin","PixPin","Snipaste"};
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try{
            for(int i=0;i<10;i++)for(int j=0;j<tools.Length;j++){
                name=tools[(i+j)%tools.Length];
                Scene(scene,hwnd,box,i+1,(i%2==0)?90:520);
            }
        }finally{timeEndPeriod(1);}
        return 0;
    }
}
