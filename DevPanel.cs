using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Net;
using System.Net.NetworkInformation;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]
partial class DevPanel : Window {
    const string local = "https://localhost:18443";
    const string lan = "https://" + ip + ":8443";
    const string portainer = "https://localhost:9443";
    static string Wsl {get {return Path.Combine(Environment.SystemDirectory, "wsl.exe");}}
    static string Wt {get {return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Microsoft\WindowsApps\wt.exe");}}
    static Brush Paint(string color) {return (Brush)new BrushConverter().ConvertFromString(color);}
    const string ink="#172E3B", green="#006956", gray="#566B79", orange="#A4530E";
    static TextBlock Label(string text,double size,string color,bool bold=false) {
        return new TextBlock{Text=text, FontSize=size,Foreground=Paint(color),
          FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal,VerticalAlignment=VerticalAlignment.Center};
    }
    static Button ActionButton(string caption, Action action, bool main=false) {
        var b=new Button{Content=caption,Height=34,MinWidth=94,Padding=new Thickness(13,0,13,0),FontSize=13,
           Background=Paint(main?green:"#EDF3F5"),Foreground=Paint(main?"White":ink),BorderThickness=new Thickness(0),
           Cursor=System.Windows.Input.Cursors.Hand,VerticalAlignment=VerticalAlignment.Center};
        var factory=new FrameworkElementFactory(typeof(Border));
        factory.SetValue(Border.CornerRadiusProperty,new CornerRadius(7));
        factory.SetValue(Border.BackgroundProperty,new TemplateBindingExtension(Button.BackgroundProperty));
        var p=new FrameworkElementFactory(typeof(ContentPresenter));
        p.SetValue(ContentPresenter.HorizontalAlignmentProperty,HorizontalAlignment.Center);
        p.SetValue(ContentPresenter.VerticalAlignmentProperty,VerticalAlignment.Center);
        factory.AppendChild(p);
        b.Template=new ControlTemplate(typeof(Button)){VisualTree=factory};
        b.IsEnabledChanged+=(s,e)=>b.Opacity=b.IsEnabled?1:0.45;
        b.MouseEnter+=(s,e)=>{if(b.IsEnabled)b.Background=Paint(main?"#085444":"#DCE9ED");};
        b.MouseLeave+=(s,e)=>b.Background=Paint(main?green:"#EDF3F5");
        b.Click+=(s,e)=>{try{action();}catch(Exception ex){MessageBox.Show(ex.Message,"无法打开");}};
        return b;
    }
    class Row {
        public TextBlock message, tag;
        public Border badge;
        public Button button;
        public void Set(string state,string tip,int status=0) {
            tag.Text=state;message.Text=tip;
            tag.Foreground=Paint(status>0?green:status<0?orange:gray);
            badge.Background=Paint(status>0?"#DDF6EB":status<0?"#FFF0DA":"#EDF2F6");
        }
    }
    StackPanel page=new StackPanel{Margin=new Thickness(26,22,26,18)};
    Row ubuntu,manager,vault,network,storage;
    TextBlock time;
    Button refresh,folder;
    bool busy;
    Row AddRow(string title, string tip,string caption, Action action, bool primary=false) {
        var r=new Row();
        var grid=new Grid();
        r.button=ActionButton(caption,action,primary);
        r.button.HorizontalAlignment=HorizontalAlignment.Right;
        grid.Children.Add(r.button);
        var body=new StackPanel{VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Left};
        var top=new StackPanel{Orientation=Orientation.Horizontal};
        top.Children.Add(Label(title,16,ink,true));
        r.tag=Label("",12,gray,true);
        r.badge=new Border{Child=r.tag, CornerRadius=new CornerRadius(5), Padding=new Thickness(8,2,8,2), Margin=new Thickness(12,0,0,0)};
        top.Children.Add(r.badge);
        body.Children.Add(top);
        r.message=Label("",13,gray);
        r.message.Margin=new Thickness(0,5,0,0);
        r.message.MaxWidth=462;
        r.message.TextTrimming=TextTrimming.CharacterEllipsis;
        r.message.HorizontalAlignment=HorizontalAlignment.Left;
        body.Children.Add(r.message);
        grid.Children.Add(body);
        page.Children.Add(new Border{Background=Brushes.White,CornerRadius=new CornerRadius(11),Padding=new Thickness(18,0,18,0),
           Margin=new Thickness(0,0,0,9),Height=77,Child=grid});
        r.Set("待检查",tip);
        return r;
    }
    static void Open(string name,string args="") {Process.Start(new ProcessStartInfo(name,args){UseShellExecute=true});}
    void Terminal() {
        string args="-d Ubuntu --cd /root/workspace";
        if(File.Exists(Wt))Open(Wt,"new-tab "+Wsl+" "+args);else Open(Wsl,args);
        time.Text="打开终端后，请保持窗口开启并刷新状态。";
        DelayedCheck();
    }
    async void DelayedCheck(){await Task.Delay(4800);if(IsVisible) Check();}
    DevPanel() {
        Title="开发面板  ·  Ubuntu";FontFamily=new FontFamily("Microsoft YaHei UI");
        Background=Paint("#F2F6F7");Width=704;SizeToContent=SizeToContent.Height;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;ResizeMode=ResizeMode.CanMinimize;
        UseLayoutRounding=true;
        TextOptions.SetTextFormattingMode(this,TextFormattingMode.Display);
        var header=new Grid{Margin=new Thickness(0,0,0,18)};
        var h=new StackPanel();
        h.Children.Add(Label("开发环境",25,ink,true));
        time=Label("正在读取本机状态…",13,gray);
        time.Margin=new Thickness(0,5,0,0);
        h.Children.Add(time);header.Children.Add(h);
        refresh=ActionButton("刷新状态",Check);
        refresh.HorizontalAlignment=HorizontalAlignment.Right;header.Children.Add(refresh);page.Children.Add(header);
        ubuntu=AddRow("Ubuntu  /  WSL 2","/root/workspace","打开终端",Terminal,true);
        manager=AddRow("Portainer","localhost:9443","容器面板",()=>Open(portainer));
        vault=AddRow("Vaultwarden","localhost:18443","本机密码库",()=>Open(local));
        network=AddRow("局域网入口",ip+":8443","服务说明",()=>Open(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),"Docker 服务说明.md")));
        storage=AddRow("E 盘备份仓库","按需读取默认目录，刷新状态时跳过此盘。","检查目录",CheckStorage);
        manager.button.IsEnabled=vault.button.IsEnabled=false;
        var foot=new StackPanel{Orientation=Orientation.Horizontal,Margin=new Thickness(0,6,0,0)};
        folder=ActionButton("项目文件夹",OpenFolder);folder.IsEnabled=false;
        foot.Children.Add(folder);
        var bm=ActionButton("备份管理器",()=>Open(backup));bm.Margin=new Thickness(10,0,0,0);foot.Children.Add(bm);
        var hint=Label("关闭面板不会停止 Ubuntu 或容器。",12,gray);hint.Margin=new Thickness(20,0,0,0);
        foot.Children.Add(hint);page.Children.Add(foot);
        Content=new ScrollViewer{Background=Background,Content=page,VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
        MaxHeight=SystemParameters.WorkArea.Height-10;
    }
    static string Names(string args) {
        var psi=new ProcessStartInfo(Wsl,args){UseShellExecute=false,CreateNoWindow=true,
            RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.Unicode};
        using(var p=Process.Start(psi)){
            var read=p.StandardOutput.ReadToEndAsync();
            p.StandardError.ReadToEndAsync();
            if(!p.WaitForExit(4500)){try{p.Kill();}catch{}throw new TimeoutException();}
            if(p.ExitCode!=0 || !read.Wait(1000))throw new IOException();
            return read.Result.Replace("\0","").Trim('\uFEFF',' ','\r','\n');
        }
    }
    static bool Running() {
        return HasUbuntu(Names("--list --running --quiet"));
    }
    static bool HasUbuntu(string names){
        return names.Split('\n').Any(n=>String.Equals(n.Trim(),"Ubuntu",StringComparison.OrdinalIgnoreCase));
    }
    void OpenFolder(){
        if(Running())Open(@"\\wsl.localhost\Ubuntu\root\workspace");
        else Check();
    }
    static bool AddressHere(){
        return NetworkInterface.GetAllNetworkInterfaces().Where(n=>n.OperationalStatus==OperationalStatus.Up)
          .SelectMany(n=>n.GetIPProperties().UnicastAddresses).Any(a=>a.Address.ToString()==ip);
    }
    static string Health(string host) {
        try{

            var req=(HttpWebRequest)WebRequest.Create(host+"/alive");
            req.Proxy=null;req.AllowAutoRedirect=false;req.Timeout=3000;req.ReadWriteTimeout=2000;
            req.KeepAlive=false;
            using(var response=(HttpWebResponse)req.GetResponse()){
                if(response.StatusCode!=HttpStatusCode.OK)return "HTTP "+(int)response.StatusCode;
                using(var reader=new StreamReader(response.GetResponseStream())){
                    char[] data=new char[100];int size=reader.ReadBlock(data,0,data.Length);
                    DateTime dt;
                    return DateTime.TryParse(new string(data,0,size).Trim().Trim('"'),System.Globalization.CultureInfo.InvariantCulture,
                       System.Globalization.DateTimeStyles.RoundtripKind,out dt)?"正常":"响应异常";
                }
            }
        }catch(WebException ex){
            if(ex.Response!=null)ex.Response.Close();
            switch(ex.Status){
                case WebExceptionStatus.TrustFailure: return "证书异常";
                case WebExceptionStatus.SecureChannelFailure: return "TLS 异常";
                case WebExceptionStatus.Timeout: return "超时";
                default:return "未连通";
            }
        }catch{return "检查失败";}
    }
    class Result {public bool running,listener,addr;public string here="已跳过",other="已跳过";}
    static Result Inspect() {
        var r=new Result{running=Running(),addr=AddressHere()};

        if(r.running){
            r.listener=IPGlobalProperties.GetIPGlobalProperties().GetActiveTcpListeners().Any(a=>a.Port==9443 && (IPAddress.IsLoopback(a.Address)||a.Address.Equals(IPAddress.Any)||a.Address.Equals(IPAddress.IPv6Any)));
            var task=Task.Run(()=>Health(local));
            if(r.addr)r.other=Health(lan);
            r.here=task.Result;
            if((r.here!="正常" || r.other!="正常") && !Running())return new Result{addr=r.addr};
        }
        return r;
    }
    void Display(Result r){
        ubuntu.Set(r.running?"运行中":"已停止",r.running?"工作目录   /root/workspace":"启动后请保持终端开启，等待几秒再刷新状态。",r.running?1:0);
        ubuntu.button.Content=r.running?"打开终端":"启动终端";
        folder.IsEnabled=r.running;
        manager.Set(!r.running?"已跳过":r.listener?"端口监听中":"未监听","localhost:9443   ·   只检测端口是否在监听。",!r.running?0:r.listener?1:-1);
        manager.button.IsEnabled=r.running&&r.listener;
        vault.Set(r.here,"localhost:18443   ·   通过 HTTPS 检查 /alive。",!r.running?0:r.here=="正常"?1:-1);
        vault.button.IsEnabled=r.running&&r.here=="正常";
        network.Set(!r.addr?"地址已变化":r.other,ip+":8443   ·   "+(!r.addr?"本机没有该地址，请核对服务说明。":!r.running?"Ubuntu 已停止，跳过转发检查。":"由本机检测，其他设备需另行验证。"),
            !r.addr?-1:!r.running?0:r.other=="正常"?1:-1);
        time.Text="更新于 "+DateTime.Now.ToString("HH:mm:ss")+"    ·    "+(r.running && (r.here!="正常" || r.other!="正常")?"如刚启动，请稍等几秒再刷新。":"仅按需检查，刷新不会启动 Ubuntu。");
    }
    async void Check(){
        if(busy)return;
        busy=true;refresh.IsEnabled=false;time.Text="正在检查服务…";
        folder.IsEnabled=manager.button.IsEnabled=vault.button.IsEnabled=false;
        try{Display(await Task.Run(()=>Inspect()));}
        catch{
            ubuntu.Set("未知","读取失败，请在终端运行 wsl -l -v 核对。",-1);
            foreach(var row in new[]{manager,vault,network})row.Set("未知","未完成检查，请稍后刷新。");
            time.Text="未能读取环境状态。";
        }finally{busy=false;refresh.IsEnabled=true;}
    }
    static string[] Storage(string repos){
        try{
            int total=0,withSnapshots=0;
            foreach(var path in Directory.EnumerateDirectories(repos)){
                if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)continue;
                if(!File.Exists(Path.Combine(path,"config")))continue;
                total++;
                string snapshots=Path.Combine(path,"snapshots");
                if(Directory.Exists(snapshots)&&Directory.EnumerateFiles(snapshots).Any())withSnapshots++;
            }
            return new[]{total==0?"未发现仓库":withSnapshots+" / "+total+" 有快照文件","仅读取默认目录结构，未校验数据或其他备份位置。"};
        }catch(DirectoryNotFoundException){return new[]{"未找到目录",repos};}
        catch{return new[]{"无法读取","请检查 E 盘连接及目录访问权限。"};}
    }
    async void CheckStorage(){
        storage.button.IsEnabled=false;storage.Set("读取中",repos);
        var s=await Task.Run(()=>Storage(repos));
        storage.Set(s[0],DateTime.Now.ToString("HH:mm")+"   ·   "+s[1]);
        storage.button.IsEnabled=true;
    }
    [STAThread] static int Main(string[] args) {
        #if PREVIEW
        if(args.Length==2 && args[0]=="--preview"){
            var d=new DevPanel();var data=Inspect();
            d.Display(data);
            var root=(FrameworkElement)d.Content;
            root.Measure(new Size(680,1000));root.Arrange(new Rect(0,0,680,root.DesiredSize.Height));root.UpdateLayout();
            var image=new RenderTargetBitmap(680,(int)Math.Ceiling(root.ActualHeight),96,96,PixelFormats.Pbgra32);
            image.Render(root);var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(image));
            using(var f=new FileStream(args[1],FileMode.CreateNew))enc.Save(f);
            return data.running?10:0;
        }
        #endif
        var app=new Application();var win=new DevPanel();win.Loaded+=(s,e)=>win.Check();return app.Run(win);
    }
}
