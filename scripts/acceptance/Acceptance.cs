// A second entry point for the script running on a GitHub-hosted Windows guest.
// Windows and input belong exclusively to the ephemeral test session.
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Windows.Forms;
using System.IO;
using System.Runtime.InteropServices;

class Acceptance {
    [STAThread] static int Main(string[] args){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v050" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.AcceptanceRun(args);
    }
}
partial class DesktopLab{
    [DllImport("user32.dll")]static extern bool RegisterHotKey(IntPtr hwnd,int id,uint mod,uint key);
    [DllImport("user32.dll")]static extern bool UnregisterHotKey(IntPtr hwnd,int id);
    static void Exclusions(){
        Focus();Thread.Sleep(1800);
        bool released=RegisterHotKey(IntPtr.Zero,481,0,112);
        bool other=RegisterHotKey(IntPtr.Zero,482,0,114);
        if(released)UnregisterHotKey(IntPtr.Zero,481);
        if(other)UnregisterHotKey(IntPtr.Zero,482);
        Console.WriteLine("HOTKEY F1-released={0} F3-released={1}",released,other);
        if(!released||other)throw new Exception("Incorrect application exclusions");
        form.Invoke((Action)delegate{form.Hide();});Thread.Sleep(1000);
        bool lost=RegisterHotKey(IntPtr.Zero,483,0,112);
        if(lost){UnregisterHotKey(IntPtr.Zero,483);throw new Exception("Primary key was not restored");}
        Console.WriteLine("HOTKEY F1 restored");
    }

    static void CancelText(){
        PictureBox card=null;
        form.Invoke((Action)delegate{
            card=new PictureBox{Bounds=new Rectangle(133,236,430,56),Image=LineBitmap("取消 Cancel 071",2)};
            form.Controls.Add(card);card.BringToFront();
        });
        for(int i=0;i<2;i++){
            Focus();
            if(QuickPrompt(QuickKey())<0)throw new Exception("No OCR window");
            DragLine();
            string marker="clipboard-"+i;
            Clipboard.SetText(marker);
            if(i==1)Tap(27);
            Thread.Sleep(2200);
            if(Clipboard.GetText()!=marker)throw new Exception("Clipboard was overwritten");
            for(int k=0;k<3&&Overlay();k++)Tap(27);
        }
        Console.WriteLine("CANCEL clipboard preserved");
    }

    // Render the full reference first. The stitcher sees only 551x341 windows.
    static Bitmap Document(int seed,int extra){
        int type=seed%4;
        var img=new Bitmap(551,341+extra);
        using(var g=Graphics.FromImage(img))
        using(var font=new Font("Segoe UI",12+seed%6,GraphicsUnit.Pixel))
        using(var title=new Font("Segoe UI",16,FontStyle.Bold,GraphicsUnit.Pixel)){
            g.Clear(type==3?Color.FromArgb(235,240,249):Color.White);
            var random=new Random(48241+seed);
            for(int y=30,i=0;y<1400;y+=27+seed%15,i++){
                string text="Review  "+random.Next(12000,99999)+"   |   "+(1+i)+"     "+random.Next(12,90)+"."+random.Next(10,99);
                if(type==0){
                    g.DrawString("Update   /   "+text,font,Brushes.DarkSlateBlue,28,y);
                    g.FillRectangle(Brushes.SteelBlue,8,y+3,8,11);
                    g.DrawLine(Pens.Gainsboro,0,y+22,550,y+22);
                }else if(type==1){
                    g.DrawString("Section "+(i+1)+"     "+text+"     Budget approved",font,Brushes.Black,32,y);
                    g.DrawLine(Pens.Gainsboro,16,0,16,img.Height);
                }else if(type==2){
                    g.FillRectangle(i%2==0?Brushes.WhiteSmoke:Brushes.AliceBlue,0,y-3,551,26);
                    g.DrawString(text+"       Workbook        sheet"+random.Next(1000),font,Brushes.Black,36,y);
                }else{
                    int x=i%2==0?20:180;
                    g.FillRectangle(i%2==0?Brushes.White:Brushes.LightBlue,x,y-3,340,24);
                    g.DrawString(text,font,Brushes.DarkSlateGray,x+8,y);
                }
            }
            g.FillRectangle(Brushes.MidnightBlue,0,0,551,26);
            g.DrawString(new[]{"Website","Document","File list","Messages"}[type],title,Brushes.White,12,1);
            g.FillRectangle(Brushes.LightGray,0,img.Height-12,551,12);
        }
        return img;
    }
    static void ShowSlice(PictureBox card,Bitmap doc,int offset){
        form.Invoke((Action)delegate{
            var prev=card.Image;
            var image=doc.Clone(new Rectangle(0,offset,551,341),PixelFormat.Format32bppArgb);
            using(var g=Graphics.FromImage(image)){
                g.DrawImageUnscaledAndClipped(doc,new Rectangle(0,0,551,26));
                g.FillRectangle(Brushes.LightGray,0,329,551,12);
            }
            card.Image=image;card.Refresh();
            if(prev!=null)prev.Dispose();
        });
    }
    static int LongSet(int start){
        PictureBox card=null;
        form.Invoke((Action)delegate{
            card=new PictureBox{Bounds=new Rectangle(85,115,551,341)};
            form.Controls.Add(card);card.BringToFront();
        });
        int failures=0;
        for(int seed=start;seed<start+25;seed++){
            int step=55+(seed*13)%61;
            using(var golden=Document(seed,step*3)){
                try{
                    ShowSlice(card,golden,0);
                    SelectArea();Tap(74);Thread.Sleep(710);StudioFocus(false);
                    int[] steps=seed%3==0?new[]{1,2,1,2,3}:new[]{1,2,3};
                    foreach(int n in steps){ShowSlice(card,golden,step*n);Thread.Sleep(390);}
                    uint seq=GetClipboardSequenceNumber();Tap(67);
                    var clock=Stopwatch.StartNew();
                    int diff=-1,width=0,height=0;
                    while(clock.ElapsedMilliseconds<2400){
                        using(var result=ReadImage(seq)){
                            if(result!=null){
                                width=result.Width;height=result.Height;
                                diff=CountDiff(Pixels(golden),Pixels(result));break;
                            }
                        }
                        Thread.Sleep(25);
                    }
                    Console.WriteLine("LONG {0},{1},{2},{3},{4},{5}",seed,seed%4,step,width,height,diff);
                    if(diff!=0||width!=551||height!=golden.Height){
                        if(failures==0)Snapshot("long-"+seed);failures++;
                    }
                }catch(Exception e){Console.WriteLine("LONG ERROR "+seed+" "+e);failures++;}
                Tap(27);Thread.Sleep(250);
                if(failures>=4)break;
            }
        }
        return failures;
    }
    public static int AcceptanceRun(string[] args){
        SetProcessDPIAware();
        sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        name="OxPin";
        if(args[0]=="cold"){
            var hwnd=new IntPtr(long.Parse(args[1]));
            comparison=true;
            SetForegroundWindow(hwnd);Thread.Sleep(600);
            var box=new Rectangle(int.Parse(args[2]),int.Parse(args[3]),272,25);
            SetCursorPos(box.Left+120,box.Top+12);Thread.Sleep(250);
            var timer=Trigger();
            while(timer.ElapsedMilliseconds<1800&&!OutlinePainted(box)){Thread.Sleep(2);}
            double t=Time(timer);bool visible=OutlinePainted(box);
            if(!visible)Snapshot("cold-"+hwnd.ToInt64());
            MouseClick(8,16);Thread.Sleep(380);
            var actual=Header(hwnd);
            Console.WriteLine("COLD {0},{1},{2},{3},{4},{5}",t,visible,actual.X,actual.Y,actual.Width,actual.Height);
            return visible&&actual==box?0:1;
        }
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try{
            switch(args[0]){
                case "rules":Exclusions();break;
                case "cancel":CancelText();break;
                case "long":return LongSet(int.Parse(args[1]));
                case "timing":
                    Measure(0,"drag");
                    for(int i=1;i<=50;i++)Measure(i,"drag");
                    break;
                default:throw new Exception("Unknown suite");
            }
        }finally{timeEndPeriod(1);}
        return 0;
    }
}
