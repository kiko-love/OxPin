// Disposable GitHub Windows VM only. Main checks the hosted-runner guard
// before creating the fixture. Clipboard text is compared in memory only.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

partial class DesktopLab {
    static string Compact(string text) {
        var b=new StringBuilder();
        foreach(char c in text) if(!char.IsWhiteSpace(c)) b.Append(c);
        return b.ToString();
    }
    static Bitmap LineBitmap(string label,int variant) {
        var bmp=new Bitmap(430,56);
        bool dark=variant%2==1;
        using(var g=Graphics.FromImage(bmp))
        using(var font=new Font("Microsoft YaHei UI",new[]{14,16,18,20}[variant%4],GraphicsUnit.Pixel)){
            g.Clear(dark?Color.FromArgb(24,28,38):Color.White);
            g.TextRenderingHint=TextRenderingHint.ClearTypeGridFit;
            g.DrawString(label,font,dark?Brushes.White:Brushes.Black,9,9);
        }
        return bmp;
    }
    static Stopwatch QuickKey(){
        Key(17,false);Key(18,false);Thread.Sleep(20);
        var clock=Stopwatch.StartNew();
        Key(84,false);Thread.Sleep(12);Key(84,true);
        Key(18,true);Key(17,true);
        return clock;
    }
    static double QuickPrompt(Stopwatch timer){
        // A visible HWND can still have the placeholder surface. Require both
        // the dark prompt and its light glyphs on this light synthetic desktop.
        while(timer.ElapsedMilliseconds<2000){
            if(Overlay()){
                using(var bmp=Grab(sw/2-100,18,200,18)){
                    int dark=0,light=0;
                    foreach(int p in Pixels(bmp)){
                        int r=(p>>16)&255, g=(p>>8)&255, b=p&255;
                        if(r>15 && r<90 && g<100 && b<115 && b>r)dark++;
                        if(r>210 && g>210 && b>210)light++;
                    }
                    if(dark>1800 && light>40)return Time(timer);
                }
            }
            Thread.Sleep(2);
        }
        return -1;
    }
    static Stopwatch DragLine(){
        SetCursorPos(133,236);Thread.Sleep(32);
        mouse_event(2,0,0,0,UIntPtr.Zero);Thread.Sleep(16);
        for(int k=1;k<=5;k++){
            SetCursorPos(133+429*k/5,236+55*k/5);Thread.Sleep(14);
        }
        var clock=Stopwatch.StartNew();
        mouse_event(4,0,0,0,UIntPtr.Zero);
        return clock;
    }
    static int Quick(){
        name="OxPin";
        string[] labels={"工作区 Studio 17","工具箱 Tools 2026","项目代号 Blue 32",
            "文档中心 Docs 85","搜索结果 Search 12","系统状态 Online","预览 Beta 3","保存至 Desktop"};
        PictureBox card=null;
        form.Invoke((Action)delegate{
            card=new PictureBox{Bounds=new Rectangle(133,236,430,56),SizeMode=PictureBoxSizeMode.Normal};
            form.Controls.Add(card);card.BringToFront();
        });
        int exact=0,readable=0;
        if(timeBeginPeriod(1)!=0)throw new Exception("Timer unavailable");
        try{
            for(int i=0;i<=24;i++){
                string label=labels[i%labels.Length];
                form.Invoke((Action)delegate{
                    var prev=card.Image;card.Image=LineBitmap(label,(i+i/8)%4);
                    card.Refresh(); if(prev!=null)prev.Dispose();
                });
                Focus();
                uint old=GetClipboardSequenceNumber();
                var total=QuickKey();
                double open=QuickPrompt(total);
                if(open<0 || !Overlay())throw new Exception("Quick OCR shortcut did not open OxPin");
                var release=DragLine();
                string actual=null;
                while(release.ElapsedMilliseconds<5000){
                    if(GetClipboardSequenceNumber()!=old && IsClipboardFormatAvailable(13)){
                        try{actual=Clipboard.GetText();}catch(ExternalException){}
                        if(!String.IsNullOrEmpty(actual))break;
                    }
                    Thread.Sleep(2);
                }
                bool ok=!String.IsNullOrEmpty(actual) && Compact(actual)==Compact(label);
                Console.WriteLine("QUICK {0},{1},{2},{3},{4},{5}",i,open,Time(release),Time(total),!String.IsNullOrEmpty(actual),ok);
                Console.WriteLine("STRICT {0},{1}",i,actual==label);
                if(i>0 && ok)exact++;
                if(i>0 && !String.IsNullOrEmpty(actual))readable++;
                if(String.IsNullOrEmpty(actual)){
                    Checkpoint("quick-timeout");
                    Console.WriteLine("Clipboard changed={0} unicode={1}",GetClipboardSequenceNumber()!=old,IsClipboardFormatAvailable(13));
                    throw new Exception("No new clipboard text");
                }
                Thread.Sleep(450);
            }
        }finally{timeEndPeriod(1);}
        Console.WriteLine("Quick OCR readable={0}/24 exact={1}/24",readable,exact);
        return readable==24 && exact>=20?0:1;
    }
}
