// 管理当前用户的音羽语言配置。机器级 COM 注册由安装器负责。
// 许可证：GPL-3.0-or-later
#include "identity.h"
#include <msctf.h>
#include <wrl/client.h>

#include <cwchar>
#include <iterator>
#include <sddl.h>
#include <string>
#include <vector>

namespace {
using namespace otoha;
bool enabled() {
  Microsoft::WRL::ComPtr<ITfInputProcessorProfileMgr> profiles;
  TF_INPUTPROCESSORPROFILE info{};
  return SUCCEEDED(CoCreateInstance(CLSID_TF_InputProcessorProfiles, nullptr,
                                    CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&profiles))) &&
         profiles->GetProfile(TF_PROFILETYPE_INPUTPROCESSOR, language, serviceId,
                              profileId, nullptr, &info) == S_OK &&
         (info.dwFlags & TF_IPP_FLAG_ENABLED);
}

bool change(bool remove, LPCWSTR user = nullptr) {
  wchar_t cls[40]{}, profile[40]{}, spec[96]{};
  if (!StringFromGUID2(serviceId, cls, std::size(cls)) ||
      !StringFromGUID2(profileId, profile, std::size(profile)) ||
      swprintf_s(spec, L"0x%04X:%ls%ls", static_cast<unsigned>(language),
                 cls, profile) < 0)
    return false;
  auto input = LoadLibraryExW(L"input.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
  if (!input) return false;
  using Install = BOOL(WINAPI*)(LPCWSTR, DWORD);
  auto install = reinterpret_cast<Install>(GetProcAddress(input, "InstallLayoutOrTip"));
  // 只添加或移除这一项，绝不替换默认输入法或清空键盘列表。
  constexpr DWORD uninstall = 0x00000001;
  bool ok = false;
  if (remove && user) {
    // pszUserReg 相对于 HKEY_USERS。跨账户时绝不能回退到管理员的 HKCU。
    using InstallFor = BOOL(WINAPI*)(LPCWSTR, LPCWSTR, LPCWSTR, LPCWSTR, DWORD);
    auto installFor = reinterpret_cast<InstallFor>(
        GetProcAddress(input, "InstallLayoutOrTipUserReg"));
    constexpr DWORD noApplyToCurrentSession = 0x20;
    ok = installFor && installFor(user, nullptr, nullptr, spec,
                                  uninstall | noApplyToCurrentSession);
  } else {
    ok = install && install(spec, remove ? uninstall : 0);
  }
  FreeLibrary(input);
  return ok && (remove || enabled());
}
constexpr wchar_t marker[] = L"Software\\OtohaTSF\\Installer";
constexpr wchar_t entry[] = L"EnabledBySetup";

bool enableForSetup() {
  // 在原用户上下文写标记。标记失败时不新增无法追踪的键盘项。
  DWORD flag = 1;
  if (RegSetKeyValueW(HKEY_CURRENT_USER, marker, entry, REG_DWORD,
                      &flag, sizeof(flag)) != ERROR_SUCCESS) return false;
  if (enabled() || change(false)) return true;
  RegDeleteKeyValueW(HKEY_CURRENT_USER, marker, entry);
  return false;
}

bool marked(const std::wstring& sid) {
  DWORD value = 0, bytes = sizeof(value);
  auto key = sid + L"\\" + marker;
  return RegGetValueW(HKEY_USERS, key.c_str(), entry, RRF_RT_REG_DWORD,
                      nullptr, &value, &bytes) == ERROR_SUCCESS && value == 1;
}

// 只处理安装程序标记的已加载用户配置，不打开离线用户文件。
template<class Marked, class Remove>
bool cleanup(const std::vector<std::wstring>& names, Marked owns, Remove remove) {
  bool ok = true;
  for (const auto& name : names) {
    PSID sid = nullptr;
    if (name.compare(0, 4, L"S-1-") != 0 ||
        !ConvertStringSidToSidW(name.c_str(), &sid)) continue;
    LocalFree(sid);
    if (owns(name) && !remove(name)) ok = false;
  }
  return ok;
}

bool disableInstalled() {
  std::vector<std::wstring> names;
  for (DWORD i = 0;; ++i) {
    wchar_t name[256]{};
    DWORD count = static_cast<DWORD>(std::size(name));
    auto status = RegEnumKeyExW(HKEY_USERS, i, name, &count, nullptr, nullptr,
                                nullptr, nullptr);
    if (status == ERROR_NO_MORE_ITEMS) break;
    if (status != ERROR_SUCCESS) return false;
    names.emplace_back(name);
  }
  return cleanup(names, marked, [](const std::wstring& name) {
    PSID sid = nullptr;
    if (!ConvertStringSidToSidW(name.c_str(), &sid)) return false;
    TOKEN_USER* user = nullptr;
    alignas(TOKEN_USER) BYTE token[sizeof(TOKEN_USER) + SECURITY_MAX_SID_SIZE]{};
    DWORD bytes = 0;
    if (GetTokenInformation(GetCurrentProcessToken(), TokenUser, token,
                            sizeof(token), &bytes))
      user = reinterpret_cast<TOKEN_USER*>(token);
    const bool current = user && EqualSid(user->User.Sid, sid);
    LocalFree(sid);
    if (!change(true, current ? nullptr : name.c_str())) return false;
    auto key = name + L"\\" + marker;
    return RegDeleteKeyValueW(HKEY_USERS, key.c_str(), entry) == ERROR_SUCCESS;
  });
}

bool accountTest() {
  const std::wstring owner = L"S-1-5-21-1-2-3-1001";
  const std::wstring admin = L"S-1-5-21-1-2-3-1002";
  std::vector<std::wstring> removed;
  auto owns = [&](const auto& name) { return name == owner; };
  bool ok = cleanup({admin, L".DEFAULT", owner, owner + L"_Classes"}, owns,
                    [&](const auto& name) { removed.push_back(name); return true; });
  return ok && removed.size() == 1 && removed[0] == owner &&
         !cleanup({owner, admin}, owns, [](const auto&) { return false; });
}
}  // namespace

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR args, int) {
  if (FAILED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED))) return 1;
  bool ok = false;
  if (!wcscmp(args, L"--enable-installed"))
    ok = enableForSetup();
  else if (!wcscmp(args, L"--disable-installed"))
    ok = disableInstalled();
  else if (!wcscmp(args, L"--test-accounts"))
    ok = accountTest();
  else if (!wcscmp(args, L"--check"))
    ok = enabled();
  else if (!wcscmp(args, L"--enable"))
    ok = enabled() || change(false);
  else if (!wcscmp(args, L"--disable"))
    ok = change(true);
  CoUninitialize();
  return ok ? 0 : 1;
}
