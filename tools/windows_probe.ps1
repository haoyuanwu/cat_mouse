param([switch]$Close, [int]$ExpectedId=0)
$ErrorActionPreference='Stop'
if (-not ('MewstepProbe' -as [type])) {
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
public static class MewstepProbe {
 [StructLayout(LayoutKind.Sequential)] public struct PT {public int x,y;}
 [StructLayout(LayoutKind.Sequential)] public struct RECT {public int left,top,right,bottom;}
 [StructLayout(LayoutKind.Sequential)] public struct INFO {public int icon;public uint x,y;public IntPtr mask,color;}
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string name,string title);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out PT p);
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(PT p);
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern uint GetWindowLongW(IntPtr h,int index);
 [DllImport("user32.dll")] public static extern IntPtr LoadCursorW(IntPtr module,IntPtr name);
 [DllImport("user32.dll")] public static extern bool GetIconInfo(IntPtr h,out INFO i);
 [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr h);
 [DllImport("gdi32.dll")] public static extern int GetBitmapBits(IntPtr h,int size,[Out] byte[] data);
 public static string Shape(int role) {
    var h=LoadCursorW(IntPtr.Zero,(IntPtr)role);
    INFO i;
    if(!GetIconInfo(h,out i)) return "n/a";
    try{
      byte[] data=new byte[1024*1024];
      int n=GetBitmapBits(i.color==IntPtr.Zero?i.mask:i.color,data.Length,data);
      using(var sha=SHA256.Create()){
        var digest=BitConverter.ToString(sha.ComputeHash(data,0,n)).Replace("-","").Substring(0,12);
        return i.x+","+i.y+" / "+n+" / "+digest;
      }
    }finally{DeleteObject(i.mask);if(i.color!=IntPtr.Zero)DeleteObject(i.color);}
 }
}
'@
}
$ctx=[MewstepProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
try{
    $class='Mewstep.Native.Desktop.1'
    $owner=[MewstepProbe]::FindWindow($class,'Mewstep.Tray.1')
    $hwnd=[MewstepProbe]::FindWindow($class,'Mewstep.Cat')
    [uint32]$appId=0
    if ($owner -ne [IntPtr]::Zero) {
        [void][MewstepProbe]::GetWindowThreadProcessId($owner,[ref]$appId)
        $app=Get-Process -Id $appId
        if ($Close) {
            $expected=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\dist\Mewstep.exe'))
            if ($ExpectedId -ne $appId -or $app.Path -ne $expected) {throw "Unexpected process at $owner"}
            if (-not [MewstepProbe]::PostMessageW($owner,16,[IntPtr]::Zero,[IntPtr]::Zero)) {throw 'Close failed'}
            if (-not $app.WaitForExit(4500)) {throw 'Close timeout'}
            return
        }
    }
    $pos=New-Object 'MewstepProbe+PT'
    $rect=New-Object 'MewstepProbe+RECT'
    [void][MewstepProbe]::GetCursorPos([ref]$pos)
    [void][MewstepProbe]::GetWindowRect($hwnd,[ref]$rect)
    $mid=New-Object 'MewstepProbe+PT'
    $mid.x=($rect.left+$rect.right)/2
    $mid.y=($rect.top+$rect.bottom)/2
    [pscustomobject]@{
        ProcessId=$appId
        Visible=[MewstepProbe]::IsWindowVisible($hwnd)
        Width=$rect.right-$rect.left
        Height=$rect.bottom-$rect.top
        OffsetX=$mid.x-$pos.x
        OffsetY=$mid.y-$pos.y
        PassThrough=([MewstepProbe]::WindowFromPoint($mid) -ne $hwnd)
        NoFocus=([MewstepProbe]::GetForegroundWindow() -ne $hwnd)
        Style=('{0:X}' -f [MewstepProbe]::GetWindowLongW($hwnd,-20))
        Arrow=[MewstepProbe]::Shape(32512)
        Text=[MewstepProbe]::Shape(32513)
        Link=[MewstepProbe]::Shape(32649)
        Resize=[MewstepProbe]::Shape(32644)
    }
} finally {[void][MewstepProbe]::SetThreadDpiAwarenessContext($ctx)}
