#pragma once

// Minimal POSIX host shim for compiling Arduino_RPClite on Linux/macOS
// without defining ARDUINO (so MsgPack/DebugLog/Arx* use standard STL).

#include <chrono>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string>
#include <thread>

inline unsigned long millis() {
    static const auto start = std::chrono::steady_clock::now();
    const auto elapsed = std::chrono::steady_clock::now() - start;
    return static_cast<unsigned long>(
        std::chrono::duration_cast<std::chrono::milliseconds>(elapsed).count());
}

inline void delay(unsigned long ms) {
    std::this_thread::sleep_for(std::chrono::milliseconds(ms));
}

class Stream {
public:
    virtual ~Stream() = default;
    virtual int available() { return 0; }
    virtual size_t write(const uint8_t*, size_t) { return 0; }
    virtual void setTimeout(unsigned long) {}
    virtual size_t readBytes(uint8_t*, size_t) { return 0; }
    virtual void flush() {}
};
