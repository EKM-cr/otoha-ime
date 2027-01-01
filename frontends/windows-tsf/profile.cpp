// 管理当前用户的音羽语言配置。机器级 COM 注册由安装器负责。
// 许可证：GPL-3.0-or-later
#include "identity.h"
#include <msctf.h>
#include <wrl/client.h>

#include <cwchar>
#include <iterator>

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

bool change(bool remove) {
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
  bool ok = install && install(spec, remove ? uninstall : 0);
  FreeLibrary(input);
  return ok && (remove || enabled());
}
}  // namespace

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR args, int) {
  if (FAILED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED))) return 1;
  bool ok = false;
  if (!wcscmp(args, L"--check"))
    ok = enabled();
  else if (!wcscmp(args, L"--enable"))
    ok = enabled() || change(false);
  else if (!wcscmp(args, L"--disable"))
    ok = change(true);
  CoUninitialize();
  return ok ? 0 : 1;
}
