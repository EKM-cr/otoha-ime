// 音羽 Windows 前端共用的按键映射与匿名管道客户端。
// 许可证：GPL-3.0-or-later
#pragma once
#include <windows.h>

#include <string>

namespace otoha {
struct Result {
  bool consumed = false;
  std::wstring commit, preedit, candidates;
};

// 仅翻译当前输入法需要的按键。零表示交回宿主。
BYTE mapKey(WPARAM key, bool composing, bool shift, bool bypass);
BYTE translateKey(WPARAM key, bool composing);
std::wstring modulePath(HMODULE module);

class Engine {
 public:
  Engine() = default;
  Engine(const Engine&) = delete;
  Engine& operator=(const Engine&) = delete;
  ~Engine() { close(); }
  bool start(HMODULE module);
  bool ready(DWORD timeout);
  bool send(BYTE code, Result& reply);
  void reset() noexcept;
  void close();
  bool composing() const { return composing_; }

 private:
  bool read(void* dst, DWORD length, DWORD timeout);
  bool fail();
  HANDLE process_ = nullptr, input_ = nullptr, output_ = nullptr;
  bool initialized_ = false, composing_ = false;
};
}  // namespace otoha
