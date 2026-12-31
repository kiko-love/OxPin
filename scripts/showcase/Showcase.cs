using System;
using System.Drawing.Drawing2D;
using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.Threading;
using System.Windows.Forms;
using System.IO;

class Showcase {
    [STAThread] static int Main(string[] args){
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("LAB_RUNNER")!="github-hosted" ||
           Environment.GetEnvironmentVariable("GITHUB_REPOSITORY")!="kiko-love/OxPin" ||
           Environment.GetEnvironmentVariable("GITHUB_REF")!="refs/heads/bench/desktop-v050" ||
           !Environment.UserInteractive || Process.GetCurrentProcess().SessionId==0) return 90;
        return DesktopLab.Product(args[0]);
    }
}
partial class DesktopLab {
    static Color Hue(string hex) {return ColorTranslator.FromHtml("#"+hex);}
    static void Wash(Graphics g, Rectangle r,string first,string second,float angle){
        using(var b=new LinearGradientBrush(r,Hue(first),Hue(second),angle))g.FillRectangle(b,r);
    }
    // A fictional travel magazine cover, drawn on the runner before capture.
    static Bitmap Cover(){
        var image=new Bitmap(sw,sh);
        var rand=new Random(43);
        using(var g=Graphics.FromImage(image)){
            g.SmoothingMode=SmoothingMode.AntiAlias;
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            Wash(g,new Rectangle(0,0,sw,sh),"FFF6EE","FFCAA8",62);
            using(var b=new SolidBrush(Color.FromArgb(65,Color.White))){
                g.FillEllipse(b,-150,-440,1040,810);g.FillEllipse(b,420,232,975,520);
            }
            using(var path=new GraphicsPath()){
                path.AddArc(396,39,26,26,180,90);path.AddArc(425,39,26,26,270,90);
                path.AddArc(425,68,26,26,0,90);path.AddArc(396,68,26,26,90,90);path.CloseFigure();
                using(var fill=new LinearGradientBrush(new Rectangle(396,39,55,55),Hue("FFAB3E"),Hue("FF710F"),60))g.FillPath(fill,path);
            }
            using(var p=new Pen(Color.White,3.4f)){
                p.StartCap=LineCap.Round;p.EndCap=LineCap.Round;p.LineJoin=LineJoin.Round;
                foreach(int x in new[]{-1,1})foreach(int y in new[]{-1,1})
                    g.DrawLines(p,new[]{new Point(424+x*15,67+y*7),new Point(424+x*15,67+y*13),new Point(424+x*8,67+y*13)});
                g.DrawLine(p,412,67,436,67);
            }
            Caption(g,"OxPin",459,26,55,"#292134",true);
            var area=new Rectangle(95,140,834,326);
            g.SetClip(area);
            Wash(g,area,"749AAF","FFE4BE",90);
            Wash(g,new Rectangle(95,140,834,174),"87A3B0","FFC099",90);
            using(var b=new SolidBrush(Hue("FFF4D6")))g.FillEllipse(b,662,194,78,78);
            for(int i=0;i<40;i++)using(var p=new Pen(Color.FromArgb(rand.Next(12,49),Color.White),rand.Next(1,4))){
                int x=rand.Next(90,850),y=rand.Next(189,286);g.DrawLine(p,x,y,x+rand.Next(18,160),y);
            }
            string[] colors={"DA9B86","A97E7C","68667B","354D61","1B3849"};
            int[][] heights={
                new[]{235,213,251,220,259,211,275,245,281,256,288,249,272,205,230,189,201},
                new[]{240,259,225,254,276,251,293,263,294,282,301,281,308,265,228,274,224},
                new[]{200,182,234,263,277,268,288,306,307,324,317,315,305,311,273,264,200},
                new[]{228,266,253,293,301,304,326,340,350,349,345,348,329,304,284,303,273},
                new[]{282,295,300,332,335,347,352,354,369,369,369,361,351,340,331,313,292}};
            for(int j=0;j<5;j++)using(var b=new SolidBrush(Hue(colors[j]))){
                double noise=0;
                for(int x=0;x<834;x++){
                    double t=x/52.125; int k=(int)t;
                    noise=noise*0.93+rand.NextDouble()*3-1.5;
                    int y=(int)(heights[j][k]*(1+k-t)+heights[j][k+1]*(t-k)+noise);
                    if(j>2)y-=rand.Next(0,6);
                    g.FillRectangle(b,95+x,y,1,365-y>0?365-y:0);
                }
            }
            Wash(g,new Rectangle(95,365,834,110),"F7B699","416878",90);
            for(int i=0;i<900;i++){
                int x=rand.Next(95,929),y=rand.Next(366,470);
                using(var p=new Pen(Color.FromArgb(rand.Next(15,100),Math.Abs(x-687)<rand.Next(5,68)?Hue("FFEBB7"):Hue("325267"))))
                    g.DrawLine(p,x,y,x+rand.Next(4,48),y);
            }
            for(int x=95;x<930;x+=2){
                int y=(int)(300+0.24*(x-95)+Math.Sin(x/37.0)*4);
                if(x>806)y=460-(x-806)/2;
                int h=rand.Next(2,9)+Math.Max(0,240-x)/6+Math.Max(0,x-860)/5;
                if(y>473)continue;
                using(var b=new SolidBrush(Hue("102737"))){
                    g.FillRectangle(b,x,y,3,476-y);
                    g.FillPolygon(b,new[]{new Point(x-3,y+2),new Point(x,y-h),new Point(x+4,y+2)});
                }
            }
            using(var cabin=new SolidBrush(Hue("192F3F"))){
                g.FillPolygon(cabin,new[]{new Point(631,403),new Point(664,403),new Point(658,407),new Point(636,407)});
                g.FillRectangle(cabin,647,372,1,32);
            }
            g.FillPolygon(Brushes.Ivory,new[]{new Point(645,376),new Point(645,401),new Point(634,401)});
            g.FillPolygon(Brushes.SeaShell,new[]{new Point(650,381),new Point(650,401),new Point(660,401)});
            using(var f=new Font("Georgia",50,FontStyle.Regular,GraphicsUnit.Pixel))
                g.DrawString("Northbound",f,Brushes.FloralWhite,136,340);
            Caption(g,"L O F O T E N     /     N O R W A Y",145,408,13,"#FFE3C7",true);
            g.ResetClip();
        }
        return image;
    }
    static Bitmap Ticket(){
        var image=new Bitmap(sw,sh);
        using(var g=Graphics.FromImage(image)){
            Wash(g,new Rectangle(0,0,sw,sh),"F9EADF","E2EDFA",30);
            g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            g.FillRectangle(Brushes.White,52,106,497,286);
            Wash(g,new Rectangle(52,106,497,67),"20496D","237879",0);
            Caption(g,"Boarding pass",76,120,25,"#FFFFFF",true);
            Caption(g,"Oslo to Bergen",75,190,29,"#142B49",true);
            Caption(g,"Friday 16 July",77,243,21,"#395271");
            using(var p=new Pen(Hue("C9D8E7"))){p.DashStyle=DashStyle.Dash;g.DrawLine(p,68,297,532,297);}
            Caption(g,"Flight SK285",76,304,22,"#152E47",true);
            Caption(g,"Gate B12",76,345,22,"#152E47",true);
        }
        return image;
    }
    static void Desk(Bitmap content){
        form.Invoke((Action)delegate{
            var box=new PictureBox{Image=content,Dock=DockStyle.Fill};
            form.Controls.Add(box);box.BringToFront();box.Refresh();
        });
        ToDesk();
    }
    static void ToDesk(){SetCursorPos(20,140);MouseClick(2,4);Thread.Sleep(350);}
    static void FromDesk(int x,int y,int w,int h){
        Focus();Trigger();Thread.Sleep(710);
        if(!Overlay())throw new Exception("Missing overlay");
        SetCursorPos(x,y);Thread.Sleep(85);mouse_event(2,0,0,0,UIntPtr.Zero);Thread.Sleep(40);
        for(int i=1;i<=5;i++){SetCursorPos(x+i*(w-1)/5,y+i*(h-1)/5);Thread.Sleep(25);}
        mouse_event(4,0,0,0,UIntPtr.Zero);Thread.Sleep(550);
    }
    static void SaveScene(string id,int x=41,int y=50,int w=942,int h=613){
        SetCursorPos(sw-34,sh-80);Thread.Sleep(630);
        if(!IsApp(GetForegroundWindow()))throw new Exception("Missing window: "+id);
        using(var img=Grab(x,y,w,h))img.Save("showcase-"+id+".png",ImageFormat.Png);
        Console.WriteLine("Saved "+id);
    }
    static void Escape(){Tap(27);Thread.Sleep(500);}
    internal static int Product(string style) {
        SetProcessDPIAware(); sw=Screen.PrimaryScreen.Bounds.Width;sh=Screen.PrimaryScreen.Bounds.Height;
        if(sw!=1024 || sh!=768)throw new Exception("Unexpected screen size");
        var thread=new Thread(Fixture);thread.IsBackground=true;thread.SetApartmentState(ApartmentState.STA);thread.Start();
        if(!shown.WaitOne(8000))return 92;
        name="OxPin";comparison=false;
        try{
            ShowSettings();StudioFocus(true);SaveScene("settings",58,39,908,635);
            Key(18,false);Tap(115);Key(18,true);Thread.Sleep(600);
            Desk(Cover());FromDesk(95,140,834,326);SaveScene("hero",0,0,1024,580);Escape();
            Desk(Ticket());FromDesk(52,106,497,286);Tap(69);Thread.Sleep(3800);
            SaveScene("ocr",0,55,1024,390);Escape();Escape();
            Desk(Report());BeginCapture();Tap(79);Thread.Sleep(1150);StudioFocus(true);
            SaveScene("export",89,64,846,585);Tap(50);SaveScene("jpeg",89,64,846,585);Escape();
            ToDesk();OpenAssistant(76);SaveScene("text");
            Tap(50);SaveScene("table");Tap(53);SaveScene("actions");Tap(55);SaveScene("custom");Escape();
            if(style=="light"){
                var report=Report();
                using(var g=Graphics.FromImage(report))
                using(var doc=DocumentCard(false,true))g.DrawImageUnscaled(doc,85,115);
                Desk(report);OpenAssistant(70);Ctrl(13);SaveScene("review");Ctrl(13);
                Thread.Sleep(28500);SaveScene("translate");
            }
            return 0;
        }finally{form.BeginInvoke((Action)delegate{form.Close();});}
    }
}
