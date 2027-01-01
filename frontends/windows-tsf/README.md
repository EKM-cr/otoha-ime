# 音羽 Windows x64 社区前端

实验性适配，面向 Windows 10/11 x64 传统桌面应用。独立于历史小狼毫前端，不进入官方发布流程。推荐先用双栏试打程序。它不需要管理员权限，也不会注册或切换系统输入法。

## 构建与试打

需要 x64 MSVC、Windows 10/11 SDK、CMake 3.22 以上、Rust 稳定版 MSVC 工具链和 PowerShell。请使用与所装 Visual Studio 兼容的 CMake 版本。模型由使用者从可信渠道获取并核对发布方摘要，使用带内置词库的 [OMP v2.0](../../docs/MODEL_STANDARD_V2.md)。训练断点不能直接加载。

在仓库根目录执行以下命令。此例使用已下载的 Flash 1217，可参考 [安装脚本](../../tools/install.sh) 核对模型文件名和 SHA-256。

```powershell
$model = Join-Path $HOME 'Downloads\otoha-v2-flash-1217-w4dec-i8.omp'
Get-FileHash -LiteralPath $model -Algorithm SHA256
.\frontends\windows-tsf\build.ps1 -Model $model
& .\target\windows-tsf\Release\otoha-preview.exe
```

脚本支持 `-BuildDir` 和 `-Generator`，例如 `-Generator "Visual Studio 17 2022"`。请使用独立构建目录。每次构建都会更新该目录下的引擎和 `Release\model.omp`，构建前请关闭试打程序。脚本不会下载模型。首次构建可能需要 Cargo 下载锁文件列出的依赖。

左栏使用音羽，右栏使用当前系统输入法。建议在右栏按 Win + 空格切换输入法，再在两栏输入相同的连续全拼，比较首选、改错和候选翻页。

| 操作 | 按键 |
| --- | --- |
| 输入拼音 | 小写字母、隔音符 |
| 选择候选 | 空格、数字 1–5 |
| 选择和翻页 | 方向键、Page Up / Page Down |
| 系统音羽横排浮窗 | 左键单击候选选词，单击可用的左右箭头翻页。按下后移出目标再松开可取消 |
| 整句轮换 | 组句中按 Tab |
| 提交原文、取消、修改 | Enter、Esc、Backspace |
| 切换中英文 | 单按左或右 Shift，若有未提交的拼音则先提交原文。组合键不切换 |
| 临时英文透传 | Caps Lock 开启时 |

## 设置与工具箱

构建脚本用系统 .NET Framework 4.x 编译独立的 `Otoha-Settings.exe`。直接打开即可设置候选窗缩放（75% 至 150%）、字号、最大逻辑宽度、每页 3 至 9 项、浅色和深色及樱花配色。保存后切回输入应用，新引擎启动时读取。已加载旧 DLL 的应用需完全退出后再启动。双栏试打的左栏保留简单列表，每页固定五项，系统浮窗在右栏试用。

配置只在点击保存时写入 `%LOCALAPPDATA%\OtohaTSF\settings.json`。自定义短语按“小写编码=短语”每行一条，随设置明文保存，勿填入密码。关闭前文消歧后，新版客户端在握手时取得开关，跳过上文读取。默认关闭短词学习与应用记忆。没有联网更新。

支持全拼和小鹤、自然码、微软、搜狗、智能 ABC、紫光、拼音加加七种双拼。可把 Linux 版的 `custom_double_pinyin.json` 放进配置目录，再选自定义双拼。可选繁体输出、双拼紧凑显示、模糊音、全拼邻键纠错、逗号句号翻页与标点样式。双拼及修订网格使用整句计算。

| 操作 | 用法 |
| --- | --- |
| 逐字、逐词修订 | 系统组句时按 Ctrl + ↓ 打开。用方向键移动、Enter 确认替换或锁定，也可点单元格。空格提交，Esc 或 Ctrl + ↑ 收起 |
| 按音节编辑 | Ctrl + ← / → 移动，末尾 Ctrl + Backspace 删除一个音节 |
| 以词定字 | 按 `[` 或 `]` 提交当前候选的首字或末字 |
| 整句切换 | Tab 正向，Shift + Tab 反向 |
| 中英文标点 | 组句时 Ctrl + 句号切换。默认数字后的点和冒号保持半角 |
| 科学计算、换算 | `=1+2*3`、`=37c>f`、`=rmb(1234)`、`=hex(16)`，空格上屏 |
| 日期、时间、农历 | `=date`、`=time`、`=datetime`、`=timestamp`、`=utc`、`=lunar` |
| 符号和码位 | `=fh`、`=sx`、`u+4e2d`、`u+1f600` |

长句的拼音行跟随光标滚动，候选按可用宽度换行。单条太长时只缩短显示文字，选中仍提交原文。单次编码最多 256 个字符，达到上限可继续选词、回删或提交。

### 学习与记忆

两个开关默认关闭，可在设置的“学习与记忆”页分别开启。选项 `learn_words` 与 `remember_apps` 只用于系统 TSF 前端。免注册试打左栏、旧版宿主及未通过敏感范围检查的控件不产生学习记录。

- 只有宿主确认插入成功，才学习数字键、鼠标或改选后空格提交的独立短词。须为 2 至 6 个汉字，候选提供的标准拼音须能按字对齐。排除工具、自定义短语、原文、默认空格首选、矩阵和多段拼接。不会存储按键流、整句历史或光标前文。
- 首次进入观察，重复选择后参与排序。精确匹配且无前文时可升到首位，有前文时保留模型首选。手动短语优先。改选其他同音短词会降低旧偏好。带“习”的候选可高亮后按 Shift + Backspace 遗忘，普通候选仍执行退格。最多 4096 条，每词偏好计数上限为 8。
- 单按 Shift 切换时记住该程序的中英文状态，新引擎按可执行文件名的摘要恢复。最多记忆 512 个程序。同名程序、浏览器各站点共用偏好，不记录完整路径、窗口标题和英文输入内容。这里采用显式切换，不采集 Linux 版的输入回合统计。
- 短词、规范拼音、汇总次数与应用模式由当前用户的 Windows DPAPI 保护，放在 `%LOCALAPPDATA%\OtohaTSF\memory.bin`。同一 Windows 用户下的其他进程仍可能访问。写入前独占 `memory.lock`，合并最新记录，再用加密临时文件替换旧库。不可解密时保留原库，不回退到明文。
- “清空学习与应用记忆”会删除学习库并更新锁文件中的清空标记，避免旧进程把未确认选择写回。开关与手动短语保持不变。只想暂停时关闭相应开关并保存。

## 实现范围

- `otoha-preview.exe` 是并排试打窗口。`otoha-tsf.dll` 实现 TSF 文字服务，通过编辑会话把确认的文字插入选区。预编辑和候选在单独的浮窗内显示。两者共用按键映射和离线引擎。
- `otoha-tsf-engine.exe` 复用 `otoha-session`、`otoha-rt` 和 Linux 前端使用的 `otoha-ui-renderer`。数据只经父子进程间的匿名管道传输，不监听端口。支持 OTS1 旧按键和 OTS2 试打协议。系统输入法使用 `--panel` 启动 OTS3，每次请求前附加四个小端 32 位屏幕坐标。引擎返回按键消费状态、组句状态和上屏文本。候选与预编辑留在引擎进程的独立绘制线程，仅保留最新待绘制快照，整帧更新横排浮窗。鼠标操作经独立匿名管道回传帧号和页内操作，消息窗口仅负责唤醒。宿主核对帧号、前台焦点和 TSF 上下文后，复用数字选词或翻页的处理流程。
- 连续全拼从 32 个编码字符开始尝试分窗。仅当首选前缀与前一键相同、音节和汉字可以对齐时才沿音节边界切分，保留至少 14 个编码字符重算。临时前缀作为消歧上下文，未提前上屏。跨窗回删和前缀编辑会撤销对应窗口。轮换整句时重新推理。分窗可能改变长句候选，特别是错拼和歧义输入。
- 此版本开启本地上下文消歧。通过敏感范围检查后，按需读取光标或选区起点前最多 64 个 UTF-16 代码单元，不取选区或后文。读不到前文时按无上下文推理。独立试打的左栏也使用此限制。只加载同目录的 `model.omp`，不保存原始按键或光标前文，不启用统计和跟踪。候选提交或清空后清理推理上下文缓存。
- 同一文字服务实例内单按 Shift 切换中英文。英文模式下按键由应用接收，切回中文后恢复候选。更新时同时替换引擎、模型及 DLL，已经加载旧 DLL 的宿主程序须完全退出后重新打开。
- TSF 在前台线程获得焦点时预热子进程，未预热时由首键启动。线程失焦或服务停用时关闭管道。启动与推理同步等待并设有超时。系统安装可将已校验的 OMP 文件预展开为同名 `model.omp` 目录，直接使用内含的清单、提交标记、词库和权重，省去每次解包。试打程序仍可使用单个 OMP 文件。拒绝安全桌面标志及仅允许 UIElement 的环境，遇到宿主标记的密码、PIN、私密控件和只读区域时放行。未正确声明输入范围的控件需要单独验证。
- 仅覆盖 x64 桌面应用，尚无 x86、ARM64、应用容器、触摸键盘、云同步、安装器和签名。暂不支持内嵌式预编辑、光标外部变化同步及完整的多屏缩放。Linux 的常驻服务、模型管理、增量词库包、规则包与自动更新未接入本前端。测试版请勿用于敏感输入。

## 可选的 TSF 集成验证

仅供在可恢复的 Windows 测试环境中验证。下面的步骤会写入机器级 COM 和 TSF 注册信息。注册前请把同一构建的 `otoha-tsf.dll`、`otoha-tsf-engine.exe`、`model.omp` 复制到管理员管理且普通用户不可写的独立目录，如 `C:\Program Files\OtohaTSF`。不要从下载目录、共享目录、工作区或用户可写目录注册 DLL。

在管理员 x64 PowerShell 中单独执行注册命令。注册默认不强制启用或设为默认输入法。

```powershell
$dll = Join-Path $env:ProgramFiles 'OtohaTSF\otoha-tsf.dll'
& "$env:SystemRoot\System32\regsvr32.exe" $dll
```

在 Windows 语言设置的中文（简体）键盘中添加「音羽全拼 (Otoha)」，重启测试应用，必要时注销再登录。依次在记事本、浏览器文本框和编辑器验证以下行为。

1. 用 Win + 空格切换，输入 `nihao` 和长句，确认选区替换、空格、数字选词和退格。
2. 确认快捷键正常。输入未完成时切换窗口或控件，候选应关闭，返回后无旧输入。
3. 用虚构样例检查密码框、只读控件不显示候选。检查候选窗在屏幕边缘和不同缩放比例下的位置。
4. 切回其他输入法，从语言设置移除音羽键盘，关闭用过它的应用。执行以下注销命令，确认成功后再移除文件。

```powershell
$dll = Join-Path $env:ProgramFiles 'OtohaTSF\otoha-tsf.dll'
& "$env:SystemRoot\System32\regsvr32.exe" /u $dll
```

## 自动验证

```powershell
cargo test --locked --release -p otoha-rt --example otoha-tsf-engine
cargo test --locked --release -p otoha-ui-renderer --lib
cargo clippy --locked --release -p otoha-rt --example otoha-tsf-engine --no-deps -- -D warnings
ctest --test-dir target/windows-tsf -C Release --output-on-failure
```

构建脚本已执行模型检查和 CTest。离线测试以支持常用简体词语和长句的 Flash 1217 为基准。窗口测试只向本进程的隐藏控件投递合成消息。COM 测试检查工厂、线程管理器、拒绝订阅后的清理，并用模拟宿主检查正常订阅与释放。测试不调用系统注册函数，不能替代注册后的手工验证。

### 注册后的可选测试

在可交互的 Windows x64 桌面安装并启用音羽后，关闭大写锁定并松开修饰键，执行以下命令。测试使用系统注册的 DLL，更新构建目录不会自动更新系统安装。已经加载旧 DLL 的应用需要完全退出再打开。

```powershell
cmake -S frontends/windows-tsf -B target/windows-tsf -DOTOHA_TEST_INSTALLED_TSF=ON
cmake --build target/windows-tsf --config Release --target otoha-installed-test
ctest --test-dir target/windows-tsf -C Release -R tsf-installed --output-on-failure
```

测试使用临时配置和学习库，只在本进程激活音羽，验证默认空格不学习和数字选词成功后写入，再通过系统按键管理器向自己的 RichEdit 传入固定拼音，检查连续上屏、退格后单按 Shift 提交原文、英文放行、切回中文及密码框和只读控件放行。还会校验“你帮我”和“项羽兵败”后的 `gai'xia` 排序，此项依赖所用模型。候选窗可能短暂显示。用 `-DOTOHA_TEST_INSTALLED_TSF=OFF` 重新配置可关闭此项。
