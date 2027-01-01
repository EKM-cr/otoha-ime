// 许可证：GPL-3.0-or-later
#include <cstdio>

#include "client.h"
#define CHECK(expr)                                           \
  do {                                                        \
    if (!(expr)) {                                            \
      std::fprintf(stderr, "check failed at %d\n", __LINE__); \
      return 1;                                               \
    }                                                         \
  } while (0)

int main() {
  using namespace otoha;
  InputMode mode;
  CHECK(!mode.english() && !mode.release(VK_SHIFT, true));
  mode.press(0, true);
  mode.press(1L << 30, true);
  CHECK(mode.release(VK_LSHIFT, true));
  CHECK(!mode.release(VK_LSHIFT, true));
  mode.press(0, true);
  mode.cancel();
  mode.press(1L << 30, true);
  CHECK(!mode.release(VK_RSHIFT, true));
  mode.press(0, false);
  CHECK(!mode.release(VK_SHIFT, true));
  mode.press(0, true);
  CHECK(!mode.release(VK_SHIFT, false));
  CHECK(!mapKey('A', false, false, true));
  CHECK(!mapKey('K', true, true, false));
  CHECK(!mapKey(VK_RETURN, false, false, false));
  CHECK(mapKey(VK_SPACE, true, false, false) == 32);
  CHECK(mapKey('N', false, false, false) == 'n');
  Engine engine;
  CHECK(engine.start(nullptr) && engine.ready(15000));
  Result r;
  auto enter = [&](const std::string& keys) {
    for (auto c : keys)
      if (!engine.send(c, r) || !r.consumed) return false;
    return true;
  };
  CHECK(enter("nihao") && !r.preedit.empty() && !r.candidates.empty());
  CHECK(enter(" ") && !r.commit.empty() && !engine.composing());
  CHECK(enter("zhongguo1") && !r.commit.empty());
  CHECK(enter("nihaop\b\r") && r.commit == L"nihao");
  CHECK(enter("hanyu\x1b") && r.commit.empty() && !engine.composing());
  CHECK(enter("ceshi,") && !r.commit.empty() && r.commit.back() == L'，');
  CHECK(enter("zhong"));
  engine.reset();
  CHECK(!engine.composing() && enter("guo\r") && r.commit == L"guo");
  CHECK(enter("woxiangshishizhegeshurufa ") && r.commit.size() >= 8 &&
        !engine.composing());
  // 跨两个窗口后回删，原文、候选与提交边界必须仍属于完整输入。
  const std::string phrase =
      "jintianwanshangyiqiquchifanranhouwomenzaiqugongyuansanbukanfengjing";
  CHECK(enter(phrase) && engine.composing() && r.commit.empty());
  CHECK(enter(std::string(phrase.size() - 5, '\b')) && enter("\r"));
  CHECK(r.commit == L"jinti" && !engine.composing());
  CHECK(enter(phrase) && !r.candidates.empty());
  auto first = r.candidates.substr(0, r.candidates.find(L'\n'));
  CHECK(first.size() > 3 && enter(" ") && r.commit == first.substr(3));
  CHECK(!engine.composing());
  engine.close();
  CHECK(!engine.send('a', r));
  return 0;
}
