// Executes only inside the guarded disposable guest. All pixels are generated here.
using System;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Threading;
using System.IO;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
partial class DesktopLab {
    static void Tap(byte key) {Key(key,false);Thread.Sleep(36);Key(key,true);Thread.Sleep(240);}
    static void SelectArea(){
        Focus();Trigger();Thread.Sleep(580);
        if(!Overlay())throw new Exception("Missing overlay");
        Click(true);Thread.Sleep(330);
    }
    static void StudioFocus(bool export){
        IntPtr choice=IntPtr.Zero;
        EnumWindows(delegate(IntPtr hwnd,IntPtr unused){
            Rect r;
            if(IsWindowVisible(hwnd)&&IsApp(hwnd)&&GetWindowRect(hwnd,out r)&&r.B-r.T>250&&r.R-r.L>280&&((r.R-r.L>600)==export)){
                choice=hwnd;return false;
            }
            return true;
        },IntPtr.Zero);
        if(choice==IntPtr.Zero)throw new Exception("Missing studio window "+export);
        SetForegroundWindow(choice);
        Thread.Sleep(250);
        if(GetForegroundWindow()!=choice){
            Rect r;GetWindowRect(choice,out r);
            SetCursorPos(r.L+65,r.T+21);MouseClick(2,4);Thread.Sleep(250);
        }
        if(GetForegroundWindow()!=choice)throw new Exception("Studio focus unavailable");
    }
    static Bitmap Pattern(int width,int height,int offset,bool horizontal){
        var bmp=new Bitmap(width,height,PixelFormat.Format32bppArgb);
        using(var g=Graphics.FromImage(bmp)){
            int n=horizontal?width:height;
            for(int i=0;i<n;i++){
                int row=i<18?1:(i>=n-14?2:i+offset+3);
                using(var brush=new SolidBrush(Color.FromArgb((row*3)%211,(row*7)%251,(row*11)%199))){
                    if(horizontal)g.FillRectangle(brush,i,0,1,height);
                    else g.FillRectangle(brush,0,i,width,1);
                }
            }
        }
        return bmp;
    }
    sealed class FixtureScroll:PictureBox{
        public bool horizontal;
        public int offset;
        public void Render(int value){
            offset=value;
            var old=Image;Image=Pattern(551,341,offset,horizontal);Refresh();if(old!=null)old.Dispose();
        }
        protected override void WndProc(ref Message m){
            if(m.Msg==(horizontal?0x20e:0x20a)){Render(Math.Min(240,offset+60));return;}
            base.WndProc(ref m);
        }
    }
    static void Snapshot(string id){
        using(var img=Grab(0,0,sw,sh))img.Save("fixture-studio-"+id+".png",ImageFormat.Png);
    }
    static void VerifyLong(FixtureScroll card,bool horizontal,bool auto){
        form.Invoke((Action)delegate{card.horizontal=horizontal;card.Render(0);});
        SelectArea();
        if(horizontal)Key(16,false);
        Tap(74);
        if(horizontal)Key(16,true);
        Thread.Sleep(950);StudioFocus(false);
        if(auto){Tap(65);Thread.Sleep(2500);}
        else foreach(int offset in new[]{60,120,60,120,180,240}){
            form.Invoke((Action)delegate{card.Render(offset);});
            Thread.Sleep(450);
        }
        Snapshot(horizontal?"horizontal":auto?"auto":"manual");
        uint seq=GetClipboardSequenceNumber();Tap(67);
        var timer=Stopwatch.StartNew();
        while(timer.ElapsedMilliseconds<4000){
            using(var bmp=ReadImage(seq)){
                if(bmp!=null){
                    int width=horizontal?791:551,height=horizontal?341:581;
                    using(var golden=Pattern(width,height,0,horizontal)){
                        int diff=CountDiff(Pixels(bmp),Pixels(golden));
                        Console.WriteLine("SCROLL horizontal={0} auto={1} actual={2}x{3} diff={4} offset={5}",horizontal,auto,bmp.Width,bmp.Height,diff,card.offset);
                        if(diff!=0 || bmp.Width!=width || bmp.Height!=height)throw new Exception("Scroll output differs");
                    }
                    Tap(27);Thread.Sleep(450);return;
                }
            }
            Thread.Sleep(30);
        }
        throw new Exception("No image on clipboard");
    }
    static int Studio(){
        name="OxPin";comparison=false;
        var dir=Environment.GetEnvironmentVariable("LAB_EXPORT");
        FixtureScroll card=null;
        form.Invoke((Action)delegate{
            card=new FixtureScroll{Bounds=new Rectangle(85,115,551,341)};
            form.Controls.Add(card);card.BringToFront();card.Render(0);
        });
        int failed=0;
        try{
            SelectArea();Tap(79);Thread.Sleep(950);StudioFocus(true);
            foreach(string ext in new[]{"png","jpg","pdf"}){
                Tap((byte)(ext=="png"?49:ext=="jpg"?50:51));Thread.Sleep(350);
                Snapshot(ext);Tap(13);Thread.Sleep(750);
                var list=Directory.GetFiles(dir,"*."+ext);
                if(list.Length!=1)throw new Exception("No unique output "+ext);
                if(ext!="pdf")using(var bmp=new Bitmap(list[0]))using(var expected=Pattern(551,341,0,false)){
                    if(bmp.Width!=551||bmp.Height!=341 || (ext=="png"&&CountDiff(Pixels(bmp),Pixels(expected))!=0))
                        throw new Exception("Export mismatch "+ext);
                }
                Console.WriteLine("EXPORT {0} bytes={1}",ext,new FileInfo(list[0]).Length);
            }
        }catch(Exception e){failed++;Console.WriteLine(e);Snapshot("export-error");}
        Tap(27);Thread.Sleep(450);
        for(int run=0;run<3;run++){
            try{VerifyLong(card,run==1,run==2);}
            catch(Exception e){failed++;Console.WriteLine(e);Snapshot("failure-"+run);Tap(27);Thread.Sleep(650);}
        }
        return failed;
    }
}
