// 可选的 Windows 原生宿主。使用本机 WebView2 控件，不分发 Office 或 SDK 文件。
using System;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed class Window : Form {
    private readonly string url;
    private readonly bool test;
    private readonly Timer timer = new Timer();
    private dynamic view;
    private bool checking, ready, closing;
    private int result = 2;

    private Window(string address, bool probe) {
        url = address;
        test = probe;
        Text = "GlyphBend  /  字塑";
        Size = new Size(1460, 940);
        MinimumSize = new Size(960, 640);
        StartPosition = FormStartPosition.CenterScreen;
        ShowInTaskbar = !test;
        FormClosing += CheckChanges;
    }

    private static string FindControls() {
        foreach (string folder in new[] {
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"GlyphBend\WebView2"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), @"Microsoft Office\root\Office16\ADDINS\Microsoft Power Query for Excel Integrated\bin")
        }) {
            if (File.Exists(Path.Combine(folder, "Microsoft.Web.WebView2.WinForms.dll"))
                && File.Exists(Path.Combine(folder, "Microsoft.Web.WebView2.Core.dll"))
                && File.Exists(Path.Combine(folder, "WebView2Loader.dll"))) return folder;
        }
        throw new FileNotFoundException("WebView2 controls unavailable");
    }

    private async void CheckChanges(object sender, FormClosingEventArgs e) {
        if (test || closing || !ready) return;
        e.Cancel = true;
        if (checking) return;
        checking = true;
        bool dirty = true;
        try {
            var task = (Task<string>)view.ExecuteScriptAsync("!document.getElementById('dirty').hidden");
            if (await Task.WhenAny(task, Task.Delay(1500)) == task) dirty = task.Result != "false";
        } catch { }
        checking = false;
        if (dirty && MessageBox.Show(this, "可能有未保存的编辑，仍要退出吗？", "GlyphBend",
            MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
        closing = true;
        BeginInvoke(new Action(Close));
    }

    private async void Start(object sender, EventArgs args) {
        Application.Idle -= Start;

        try {
            string dir = FindControls();
            var core = Assembly.LoadFrom(Path.Combine(dir, "Microsoft.Web.WebView2.Core.dll"));
            core.GetType("Microsoft.Web.WebView2.Core.CoreWebView2Environment")
                .GetMethod("SetLoaderDllFolderPath").Invoke(null, new object[]{dir});
            var ui = Assembly.LoadFrom(Path.Combine(dir, "Microsoft.Web.WebView2.WinForms.dll"));
            view = Activator.CreateInstance(ui.GetType("Microsoft.Web.WebView2.WinForms.WebView2"));
            Control ctrl = (Control)view;
            ctrl.Dock = DockStyle.Fill;
            Controls.Add(ctrl);
            var h = ctrl.Handle;
            await (Task)view.EnsureCoreWebView2Async(null);
            view.Source = new Uri(url);
            for (int attempt = 0; attempt < 48; attempt++) {
                await Task.Delay(200);
                // 隐藏窗口不触发动画帧。测试主动请求绘制，正常启动在默认字体就绪后显示。
                string state = await (Task<string>)view.ExecuteScriptAsync(test ?
                    "(()=>{if(typeof font==='undefined'||!font)return false;if(document.querySelector('#paper path'))return true;if(!busyPreview)render();return false})()" :
                    "typeof font!=='undefined' && !!font && document.title.includes('GlyphBend')");
                if (state != "true") continue;
                ready = true;
                result = 0;
                timer.Stop();
                if (test) Application.ExitThread();
                else Show();
                return;
            }
        } catch (Exception e) {
            if (test) Console.Error.WriteLine(e.ToString());
        }
        Application.ExitThread();
    }

    [STAThread]
    static int Main(string[] args) {
        Uri address;
        if (args.Length < 1 || !Uri.TryCreate(args[0], UriKind.Absolute, out address)
            || address.Host != "127.0.0.1" || address.Scheme != "http") return 3;
        bool probe = args.Length == 2 && args[1] == "--check";
        string data = Environment.GetEnvironmentVariable("GLYPHBEND_DATA_DIR")
            ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"GlyphBend");
        Environment.SetEnvironmentVariable("WEBVIEW2_USER_DATA_FOLDER",Path.Combine(data,"WebView2"));
        if(probe)Environment.SetEnvironmentVariable("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS","--disable-gpu --disable-background-timer-throttling --disable-renderer-backgrounding");
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        using (var form = new Window(args[0],probe)) {
            var hwnd = form.Handle;
            form.FormClosed += delegate { Application.ExitThread(); };
            form.timer.Interval = 16000;
            form.timer.Tick += delegate { Application.ExitThread(); };
            form.timer.Start();
            Application.Idle += form.Start;
            Application.Run();
            return form.result;
        }
    }
}
