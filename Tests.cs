using System;
using System.IO;
partial class DevPanel {
    public static void Test(string fixture) {
        Assert(!HasUbuntu(""),"idle");
        Assert(!HasUbuntu("docker-desktop\r\nUbuntu-22.04"),"other distro");
        Assert(HasUbuntu("docker-desktop\r\nUbuntu\r\n"),"multiple distros");
        var win=new DevPanel();
        win.Display(new Result{running=false,addr=true});
        Assert(!win.manager.button.IsEnabled && !win.vault.button.IsEnabled && !win.folder.IsEnabled && win.network.tag.Text=="已跳过","offline UI");
        win.Display(new Result{running=true,addr=false,listener=true,here="正常"});
        Assert(win.manager.button.IsEnabled && win.vault.button.IsEnabled && win.folder.IsEnabled && win.network.tag.Text=="地址已变化","old address");
        win.Display(new Result{running=true,addr=true,listener=false,here="证书异常",other="超时"});
        Assert(!win.manager.button.IsEnabled && !win.vault.button.IsEnabled && win.network.tag.Text=="超时","service errors");
        Directory.CreateDirectory(fixture);
        Assert(Storage(fixture)[0]=="未发现仓库","empty repository");
        Directory.CreateDirectory(Path.Combine(fixture,"test","snapshots"));
        File.WriteAllText(Path.Combine(fixture,"test","config"),"");
        Assert(Storage(fixture)[0].StartsWith("0 / 1"),"no snapshots");
        File.WriteAllText(Path.Combine(fixture,"test","snapshots","sample"),"");
        Assert(Storage(fixture)[0].StartsWith("1 / 1"),"with snapshot file");
        Assert(Storage(Path.Combine(fixture,"absent"))[0]=="未找到目录","missing folder");
        Console.WriteLine("Local WSL running: "+Running());
        Console.WriteLine("Real repository: "+Storage(repos)[0]);
    }
    static void Assert(bool ok,string title){ if(!ok)throw new Exception(title);Console.WriteLine("OK "+title);}
}
class Tests {
    [STAThread] static void Main(){DevPanel.Test(Path.Combine(Environment.CurrentDirectory,"work",Guid.NewGuid().ToString()));}
}
