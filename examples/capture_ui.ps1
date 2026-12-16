# Saves a screenshot of the open "SmoothCat" settings window to measure\ui.png.
Add-Type -ReferencedAssemblies System.Drawing @'
using System;using System.Drawing;using System.Runtime.InteropServices;
public class CapUi{
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out RECT r);
[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);
[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();
public struct RECT{public int L,T,R,B;}
public static void Shot(string path){SetProcessDPIAware();var h=FindWindow(null,"SmoothCat");RECT r;GetWindowRect(h,out r);var b=new Bitmap(r.R-r.L,r.B-r.T);using(var g=Graphics.FromImage(b)){var dc=g.GetHdc();PrintWindow(h,dc,2);g.ReleaseHdc(dc);}b.Save(path,System.Drawing.Imaging.ImageFormat.Png);}}
'@
[CapUi]::Shot("C:\Users\Public\ss-ui.png")  # GDI+ can't save into the sandboxed temp dir
Move-Item C:\Users\Public\ss-ui.png "$PSScriptRoot\..\measure\ui.png" -Force
