// 音羽 Windows 社区前端的本地设置。只存用户明确保存的选项和短语。
// 许可证：GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;
using System.Windows.Forms;

class Settings : Form
{
    public class Phrase
    {
        public string code { get; set; }
        public string text { get; set; }
    }
    public class Options
    {
        public string scheme = "full_pinyin", theme = "light";
        public int page_size = 5, scale = 100, width = 800, font_size = 0, brace = 0, fuzzy = 0;
        public bool learn_words = false, remember_apps = false;
        public bool traditional = false, compact = false, comma_paging = false, typo = false, no_context = false,
                    no_windows = false, no_tools = false, ascii_punct = false, no_underline = false;
        public List<Phrase> phrases = new List<Phrase>();
    }
    static readonly string folder =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "OtohaTSF");
    static readonly string path = Path.Combine(folder, "settings.json");
    static readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = 262144 };
    static readonly string[] ids = { "full_pinyin", "flypy",   "zrm",    "mspy",  "sogou",
                                     "abc",         "ziguang", "jiajia", "custom" };
    static readonly string[] themes = { "light", "dark", "sakura_light", "sakura_dark" };
    static readonly Color ink = Color.FromArgb(26, 48, 61), muted = Color.FromArgb(66, 92, 108),
                          accent = Color.FromArgb(0, 112, 102);
    readonly TabControl tabs = new TabControl();
    readonly List<Action<Options>> collect = new List<Action<Options>>();
    readonly TextBox phrases = new TextBox();
    readonly Label sample = new Label();
    static Label LabelAt(Control p, string s, int x, int y, int w, int h)
    {
        var l = new Label { Text = s, ForeColor = muted, Bounds = new Rectangle(x, y, w, h),
                            TextAlign = ContentAlignment.MiddleLeft };
        p.Controls.Add(l);
        return l;
    }
    TabPage Page(string name)
    {
        var p = new TabPage(name) { BackColor = Color.White, AutoScroll = true };
        tabs.TabPages.Add(p);
        return p;
    }
    ComboBox Choices(Control p, string title, int x, int y, string[] values, int start)
    {
        LabelAt(p, title, x, y, 264, 24);
        var c = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Bounds = new Rectangle(x, y + 28, 260, 32) };
        c.Items.AddRange(values);
        c.SelectedIndex = Math.Max(0, Math.Min(start, values.Length - 1));
        p.Controls.Add(c);
        return c;
    }
    NumericUpDown Number(Control p, string title, int x, int y, int v, int min, int max, int step)
    {
        LabelAt(p, title, x, y, 264, 24);
        var c = new NumericUpDown { Bounds = new Rectangle(x, y + 28, 260, 32), Minimum = min, Maximum = max,
                                    Increment = step, Value = Math.Max(min, Math.Min(max, v)) };
        p.Controls.Add(c);
        return c;
    }
    void Toggle(Control p, string title, int x, int y, bool value, Action<Options, bool> save)
    {
        var c = new CheckBox { Text = title, Bounds = new Rectangle(x, y, 284, 30), Checked = value };
        p.Controls.Add(c);
        collect.Add(o => save(o, c.Checked));
    }
    Settings(Options a)
    {
        SuspendLayout();
        Text = "音羽  ·  设置与工具箱";
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Microsoft YaHei UI", 10);
        ForeColor = ink;
        BackColor = Color.FromArgb(244, 248, 250);
        ClientSize = new Size(660, 565);
        AutoScaleDimensions = new SizeF(96, 96);
        AutoScaleMode = AutoScaleMode.Dpi;
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        var head = LabelAt(this, "音羽  /  设置与工具箱", 24, 10, 440, 44);
        head.Font = new Font(Font.FontFamily, 16, FontStyle.Bold);
        head.ForeColor = ink;
        LabelAt(this, "仅本机生效", 535, 18, 110, 28);
        tabs.Bounds = new Rectangle(22, 66, 616, 418);
        tabs.Padding = new Point(18, 7);
        Controls.Add(tabs);
        var view = Page("候选窗");
        var theme = Choices(view, "配色", 25, 16, new[] { "浅色", "深色", "樱花浅色", "樱花深色" },
                            Array.IndexOf(themes, a.theme));
        var zoom = Number(view, "整体缩放（%）", 316, 16, a.scale, 75, 150, 5);
        var size =
            Choices(view, "字号（像素）", 25, 91,
                    new[] { "默认（17.5）" }.Concat(Enumerable.Range(12, 13).Select(i => i.ToString())).ToArray(),
                    a.font_size == 0 ? 0 : a.font_size - 11);
        var width = Number(view, "最大宽度（逻辑像素）", 316, 91, a.width, 360, 1280, 40);
        var count = Number(view, "每页候选数", 25, 166, a.page_size, 3, 9, 1);
        Toggle(view, "显示神经候选下划线", 316, 194, !a.no_underline, (o, v) => o.no_underline = !v);
        sample.Bounds = new Rectangle(25, 245, 551, 75);
        sample.TextAlign = ContentAlignment.MiddleCenter;
        sample.Text = "1  你好     2  拟好     3  你";
        view.Controls.Add(sample);
        Action preview = delegate
        {
            int i = theme.SelectedIndex;
            sample.BackColor = new[] { Color.AliceBlue, ink, Color.LavenderBlush, Color.FromArgb(63, 39, 56) }[i];
            sample.ForeColor = i % 2 == 1 ? Color.White : ink;
            var old = sample.Font;
            sample.Font = new Font(
                Font.FontFamily, (size.SelectedIndex == 0 ? 17.5f : size.SelectedIndex + 11) * (float)zoom.Value / 100,
                GraphicsUnit.Pixel);
            if (old != Font)
                old.Dispose();
        };
        zoom.ValueChanged += delegate
        {
            preview();
        };
        size.SelectedIndexChanged += delegate
        {
            preview();
        };
        theme.SelectedIndexChanged += delegate
        {
            preview();
        };
        preview();
        LabelAt(view, "字号和配色示意。长句自动换行，省略号仅用于显示。", 25, 328, 550, 35);
        collect.Add(o =>
                    {
                        o.scale = (int)zoom.Value;
                        o.width = (int)width.Value;
                        o.page_size = (int)count.Value;
                        o.theme = themes[theme.SelectedIndex];
                        o.font_size = size.SelectedIndex == 0 ? 0 : size.SelectedIndex + 11;
                    });
        var input = Page("输入");
        var scheme = Choices(input, "拼音方案", 25, 14,
                             new[] { "全拼", "小鹤双拼", "自然码", "微软双拼", "搜狗双拼", "智能 ABC", "紫光双拼",
                                     "拼音加加", "自定义双拼" },
                             Array.IndexOf(ids, a.scheme));
        var brace = Choices(input, "花括号样式", 316, 14, new[] { "「 」", "『 』", "{ }" }, a.brace);
        collect.Add(o =>
                    {
                        o.scheme = ids[scheme.SelectedIndex];
                        o.brace = brace.SelectedIndex;
                    });
        Toggle(input, "繁体中文输出", 25, 91, a.traditional, (o, v) => o.traditional = v);
        Toggle(input, "双拼显示紧凑原码", 316, 91, a.compact, (o, v) => o.compact = v);
        Toggle(input, "全拼邻键纠错", 25, 127, a.typo, (o, v) => o.typo = v);
        Toggle(input, "全拼长句分窗", 316, 127, !a.no_windows, (o, v) => o.no_windows = !v);
        Toggle(input, "默认使用英文标点", 25, 163, a.ascii_punct, (o, v) => o.ascii_punct = v);
        Toggle(input, "逗号和句号翻页", 316, 163, a.comma_paging, (o, v) => o.comma_paging = v);
        Toggle(input, "用光标前文辅助消歧", 25, 199, !a.no_context, (o, v) => o.no_context = !v);
        Toggle(input, "启用 = 和 u+ 工具入口", 316, 199, !a.no_tools, (o, v) => o.no_tools = !v);
        LabelAt(input, "模糊音", 25, 241, 225, 24);
        string[] sounds = { "z / zh",   "c / ch",   "s / sh",   "l / n",      "f / h",     "r / l",
                            "an / ang", "en / eng", "in / ing", "ian / iang", "uan / uang" };
        for (int i = 0; i < sounds.Length; i++)
        {
            int bit = 1 << i;
            var b = new CheckBox { Bounds = new Rectangle(25 + 141 * (i % 4), 268 + 32 * (i / 4), 139, 30),
                                   Text = sounds[i], Checked = (a.fuzzy & bit) != 0 };
            input.Controls.Add(b);
            collect.Add(o =>
                        {
                            if (b.Checked)
                                o.fuzzy |= bit;
                        });
        }
        var custom = Page("自定义短语");
        LabelAt(custom, "每行输入一条“小写编码=短语”。同一编码可写多行，按行排序。", 25, 12, 560, 36);
        LabelAt(custom, "例如  yx=音羽输入法", 25, 46, 555, 26);
        phrases.Bounds = new Rectangle(25, 83, 550, 219);
        phrases.Multiline = true;
        phrases.AcceptsReturn = true;
        phrases.ScrollBars = ScrollBars.Vertical;
        phrases.Lines = a.phrases.Select(p => p.code + "=" + p.text).ToArray();
        custom.Controls.Add(phrases);
        LabelAt(custom, "只在点击保存时把这些短语明文写入本机设置。请勿填写口令或其他敏感信息。", 25, 310, 550, 54);
        var memory = Page("学习与记忆");
        Toggle(memory, "自动学习主动选择的短词", 25, 16, a.learn_words, (o, v) => o.learn_words = v);
        LabelAt(
            memory,
            "用数字键、鼠标或改选后按空格，记住 2 至 6 字的独立候选。选择两次后提高优先级。直接按空格接受首选不计入。",
            25, 48, 550, 62);
        Toggle(memory, "按应用记住中英文状态", 25, 116, a.remember_apps, (o, v) => o.remember_apps = v);
        LabelAt(memory, "记住单按 Shift 切换的状态。同名程序共用偏好，不区分窗口或网页。", 25, 149, 548, 48);
        LabelAt(memory,
                "学习库使用当前 Windows 账户加密。不会保存前文、原始按键或窗口标题。高亮带“习”的候选，按 Shift + " +
                "退格可单独遗忘。",
                25, 203, 550, 70);
        var clear = new Button { Text = "清空学习与应用记忆", Bounds = new Rectangle(25, 294, 207, 42),
                                 FlatStyle = FlatStyle.Flat, ForeColor = Color.Firebrick };
        clear.Click += delegate
        {
            if (MessageBox.Show(this, "删除本机已学短词和应用中英文偏好？自定义短语和其他设置会保留。",
                                "清空学习与应用记忆", MessageBoxButtons.OKCancel, MessageBoxIcon.Warning,
                                MessageBoxDefaultButton.Button2) != DialogResult.OK)
                return;
            try
            {
                ClearMemory(folder);
                MessageBox.Show(this, "已清空。开关状态保持不变。", "音羽");
            }
            catch (IOException)
            {
                MessageBox.Show(this, "学习库正在使用或无法删除，请稍后重试。", "音羽");
            }
            catch (UnauthorizedAccessException)
            {
                MessageBox.Show(this, "无法访问本地学习库。", "音羽");
            }
        };
        memory.Controls.Add(clear);
        LabelAt(memory, "关闭开关可暂停学习，清空会立即删除数据。", 244, 285, 330, 63);
        var help = Page("工具与快捷键");
        string[,] rows = { { "=1+2*3    =37c>f", "计算、单位换算，空格提交结果" },
                           { "=rmb(1234)    =hex(16)", "人民币大写、进制换算" },
                           { "=date    =time    =lunar", "日期、时间、农历" },
                           { "=fh    =sx    u+4e2d", "符号、数学符号、Unicode 码位" },
                           { "Ctrl + ↓    /    Esc", "展开逐字修订网格、收起网格" },
                           { "方向键    /    Enter    /    空格", "在网格中移动、确认替换、提交" },
                           { "Ctrl + ← →    /    Ctrl + 退格", "按音节移动、从末尾删除音节" },
                           { "[    /    ]    /    Ctrl + 句号", "选首字、末字、组句时切换标点" },
                           { "Tab    /    Shift + Tab", "切换整句、反向切换" },
                           { "Shift    /    Enter", "原文上屏并切换中英文、只上屏原文" } };
        for (int i = 0; i < rows.GetLength(0); i++)
        {
            LabelAt(help, rows[i, 0], 22, 11 + i * 35, 252, 31).ForeColor = accent;
            LabelAt(help, rows[i, 1], 277, 11 + i * 35, 315, 31);
        }
        LabelAt(this, "保存后切回输入应用生效，必要时重新打开应用。", 23, 499, 450, 44);
        var save = new Button { Text = "保存设置", BackColor = accent, ForeColor = Color.White,
                                FlatStyle = FlatStyle.Flat, Bounds = new Rectangle(496, 501, 142, 40) };
        save.FlatAppearance.BorderSize = 0;
        save.Click += delegate
        {
            try
            {
                SaveOptions(Gather());
                Close();
            }
            catch (Exception e)
            {
                MessageBox.Show(this, e.Message, "无法保存设置");
            }
        };
        Controls.Add(save);
        ResumeLayout(true);
    }
    Options Gather()
    {
        var o = new Options();
        foreach (var write in collect)
            write(o);
        foreach (var line in phrases.Lines)
        {
            if (String.IsNullOrWhiteSpace(line))
                continue;
            var pair = line.Split(new[] { '=' }, 2);
            if (pair.Length != 2 || !Regex.IsMatch(pair[0], "^[a-z]{1,32}$") || String.IsNullOrWhiteSpace(pair[1]) ||
                pair[1].Any(Char.IsControl) || Encoding.UTF8.GetByteCount(pair[1]) > 512)
                throw new Exception("请检查短语格式。编码限 1 至 32 个小写字母，短语限 512 个 UTF-8 字节。");
            o.phrases.Add(new Phrase { code = pair[0], text = pair[1] });
        }
        if (o.scheme == "custom" && !File.Exists(Path.Combine(folder, "custom_double_pinyin.json")))
            throw new Exception("请先把音羽双拼键位文件 custom_double_pinyin.json 放入 " + folder);
        return o;
    }
    static void ClearMemory(string dir)
    {
        Directory.CreateDirectory(dir);
        using (var gate = new FileStream(Path.Combine(dir, "memory.lock"), FileMode.OpenOrCreate, FileAccess.ReadWrite,
                                         FileShare.None))
        {
            var generation = Guid.NewGuid().ToByteArray();
            gate.Write(generation, 0, generation.Length);
            gate.Flush(true);
            File.Delete(Path.Combine(dir, "memory.new"));
            File.Delete(Path.Combine(dir, "memory.bin"));
        }
    }
    static void SaveOptions(Options o)
    {
        string contents = json.Serialize(o);
        if (Encoding.UTF8.GetByteCount(contents) > 262144)
            throw new Exception("设置总长度不能超过 256 KiB，请减少短语。");
        Directory.CreateDirectory(folder);
        string tmp = Path.Combine(folder, Path.GetRandomFileName());
        try
        {
            File.WriteAllText(tmp, contents, new UTF8Encoding(false));
            if (File.Exists(path))
                File.Replace(tmp, path, null);
            else
                File.Move(tmp, path);
        }
        finally
        {
            if (File.Exists(tmp))
                File.Delete(tmp);
        }
    }
    [STAThread]
    static int Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        if (args.Length == 1 && args[0] == "--check")
        {
            string dir = Path.Combine(Path.GetTempPath(), "OtohaTest-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(dir);
            File.WriteAllBytes(Path.Combine(dir, "memory.bin"), new byte[] { 1 });
            File.WriteAllBytes(Path.Combine(dir, "memory.new"), new byte[] { 2 });
            ClearMemory(dir);
            string marker = Path.Combine(dir, "memory.lock");
            if (new FileInfo(marker).Length != 16)
                return 1;
            File.Delete(marker);
            Directory.Delete(dir, false);
            using (var f = new Settings(
                       new Options { scale = 85, font_size = 16, fuzzy = 5, scheme = "flypy", learn_words = true }))
            {
                f.phrases.Text = "yx=音羽";
                var r = json.Deserialize<Options>(json.Serialize(f.Gather()));
                return r.learn_words && !r.remember_apps && r.scale == 85 && r.fuzzy == 5 &&
                               r.phrases[0].text == "音羽" && r.scheme == "flypy" && r.font_size == 16
                           ? 0
                           : 1;
            }
        }
        try
        {
            Application.Run(
                new Settings(File.Exists(path) ? json.Deserialize<Options>(File.ReadAllText(path)) : new Options()));
            return 0;
        }
        catch (Exception)
        {
            MessageBox.Show("请检查本地设置文件，原文件已保留。\n" + path, "音羽");
            return 1;
        }
    }
}
