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
        var wait=Stopwatch.StartNew();
        do{
        EnumWindows(delegate(IntPtr hwnd,IntPtr unused){
            Rect r;
            if(IsWindowVisible(hwnd)&&IsApp(hwnd)&&GetWindowRect(hwnd,out r)&&r.B-r.T>250&&r.R-r.L>280&&((r.R-r.L>600)==export)){
                choice=hwnd;return false;
            }
            return true;
        },IntPtr.Zero);
        if(choice==IntPtr.Zero)Thread.Sleep(80);
        }while(choice==IntPtr.Zero&&wait.ElapsedMilliseconds<4500);
        if(choice==IntPtr.Zero){
            EnumWindows(delegate(IntPtr hwnd,IntPtr unused){
                Rect r;
                if(IsApp(hwnd)&&GetWindowRect(hwnd,out r))Console.WriteLine("WINDOW visible={0} size={1}x{2}",IsWindowVisible(hwnd),r.R-r.L,r.B-r.T);
                return true;
            },IntPtr.Zero);
            throw new Exception("Missing studio window "+export);
        }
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
    // Pixel fixture encodes https://example.invalid/00123. Its payload must
    // only be copied after explicit confirmation inside the result panel.
    static void VerifyCode(FixtureScroll card){
        string[] matrix={
            "000000000000000000000000000000000",
            "000000000000000000000000000000000",
            "000000000000000000000000000000000",
            "000000000000000000000000000000000",
            "000011111110001110100011111110000",
            "000010000010011001101010000010000",
            "000010111010000110010010111010000",
            "000010111010100001011010111010000",
            "000010111010110110101010111010000",
            "000010000010000011100010000010000",
            "000011111110101010101011111110000",
            "000000000000001110011000000000000",
            "000011000111010001100000110000000",
            "000001010001010110111101111100000",
            "000001101010001000011001010110000",
            "000010111100010010101011010010000",
            "000001111110010100011011000010000",
            "000010110000110111011001000100000",
            "000010010110011010110011110110000",
            "000010010101110010100111011010000",
            "000010111010110001101111101000000",
            "000000000000100111001000100000000",
            "000011111110111111101010100010000",
            "000010000010100010111000100110000",
            "000010111010001001111111101100000",
            "000010111010011110101110000110000",
            "000010111010001000110000011010000",
            "000010000010101100011101100010000",
            "000011111110101010101010010010000",
            "000000000000000000000000000000000",
            "000000000000000000000000000000000",
            "000000000000000000000000000000000",
            "000000000000000000000000000000000"
        };
        form.Invoke((Action)delegate{
            var img=new Bitmap(551,341);
            using(var g=Graphics.FromImage(img)){
                g.Clear(Color.White);
                for(int y=0;y<matrix.Length;y++)for(int x=0;x<matrix[y].Length;x++){
                    if(matrix[y][x]=='1')g.FillRectangle(Brushes.Black,142+8*x,35+8*y,8,8);
                }
            }
            var old=card.Image;card.Image=img;card.Refresh();old.Dispose();
        });
        // The clipboard owner must keep servicing WM_DESTROYCLIPBOARD. The
        // STA driver blocks while measuring input. Use the pumping form thread.
        form.Invoke((Action)delegate{Clipboard.SetText("unmodified");});
        SelectArea();Tap(81);Thread.Sleep(800);Snapshot("qr");
        if(Clipboard.GetText()!="unmodified")throw new Exception("Unrequested copy");
        Key(17,false);Tap(13);Key(17,true);
        var copied=Stopwatch.StartNew();
        while(Overlay()&&copied.ElapsedMilliseconds<2000){Application.DoEvents();Thread.Sleep(10);}
        if(Overlay()||Clipboard.GetText()!="https://example.invalid/00123")throw new Exception("QR mismatch");
        Console.WriteLine("QR explicit copy verified");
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
        try{VerifyCode(card);}
        catch(Exception e){failed++;Console.WriteLine(e);Snapshot("qr-error");}
        return failed;
    }
}
