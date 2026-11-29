#include <Arduino_RPClite.h>

#include <cerrno>
#include <csignal>
#include <cstdio>
#include <cstring>
#include <fcntl.h>
#include <iostream>
#include <poll.h>
#include <string>
#include <termios.h>
#include <unistd.h>

#if defined(__APPLE__)
#include <util.h>
#else
#include <pty.h>
#endif

namespace {

volatile sig_atomic_t g_stop = 0;

void handle_signal(int) {
    g_stop = 1;
}

bool set_raw_tty(int fd) {
    struct termios tio {};
    if (tcgetattr(fd, &tio) != 0) {
        return false;
    }
    cfmakeraw(&tio);
    tio.c_cc[VMIN] = 0;
    tio.c_cc[VTIME] = 0;
    return tcsetattr(fd, TCSANOW, &tio) == 0;
}

class FdTransport final : public ITransport {
public:
    explicit FdTransport(int fd) : fd_(fd) {}

    bool available() override {
        struct pollfd pfd {};
        pfd.fd = fd_;
        pfd.events = POLLIN;
        const int rc = ::poll(&pfd, 1, 0);
        return rc > 0 && (pfd.revents & POLLIN) != 0;
    }

    size_t write(const uint8_t* data, size_t size) override {
        size_t written = 0;
        while (written < size) {
            const ssize_t n = ::write(fd_, data + written, size - written);
            if (n > 0) {
                written += static_cast<size_t>(n);
                continue;
            }
            if (n < 0 && errno == EINTR) {
                continue;
            }
            if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
                struct pollfd pfd {};
                pfd.fd = fd_;
                pfd.events = POLLOUT;
                ::poll(&pfd, 1, 50);
                continue;
            }
            break;
        }
        return written;
    }

    size_t read(uint8_t* buffer, size_t size) override {
        if (size == 0 || !available()) {
            return 0;
        }
        for (;;) {
            const ssize_t n = ::read(fd_, buffer, size);
            if (n > 0) {
                return static_cast<size_t>(n);
            }
            if (n < 0 && errno == EINTR) {
                continue;
            }
            return 0;
        }
    }

    size_t read_byte(uint8_t& r) override {
        return read(&r, 1);
    }

    // Required by Arduino_RPClite >= 0.4.0 (omits `override` to also compile on 0.3.1).
    void flush() {}

    bool is_hung_up() const {
        struct pollfd pfd {};
        pfd.fd = fd_;
        pfd.events = POLLIN;
        const int rc = ::poll(&pfd, 1, 0);
        if (rc < 0 && errno != EINTR) {
            return true;
        }
        return rc > 0 && (pfd.revents & (POLLERR | POLLNVAL)) != 0;
    }

private:
    int fd_;
};

struct BlinkConfig {
    MsgPack::str_t k_interval{"interval_ms"};
    uint32_t interval_ms{500};
    MsgPack::str_t k_enabled{"enabled"};
    bool enabled{true};
    MsgPack::str_t k_duty{"duty_cycle"};
    float duty_cycle{0.5f};

    MSGPACK_DEFINE_MAP(k_interval, interval_ms, k_enabled, enabled, k_duty, duty_cycle);
};

int32_t g_notify_sum = 0;
bool g_has_pending_host_call = false;
MsgPack::str_t g_pending_host_method;
int32_t g_pending_host_arg = 0;
int32_t g_last_host_reply = 0;

bool register_route(RPCClient& client, const char* method) {
    bool ok = false;
    if (!client.call("$/register", ok, MsgPack::str_t(method)) || !ok) {
        std::fprintf(stderr, "rpclite_peer: $/register failed for '%s': code=%d msg=%s\n",
                     method, client.lastError.code, client.lastError.traceback.c_str());
        return false;
    }
    return true;
}

}  // namespace

int main(int argc, char** argv) {
    std::signal(SIGINT, handle_signal);
    std::signal(SIGTERM, handle_signal);
    std::signal(SIGPIPE, SIG_IGN);

    bool create_pty = false;
    std::string serial_path;

    for (int i = 1; i < argc; ++i) {
        const std::string arg = argv[i];
        if (arg == "--create-pty") {
            create_pty = true;
        } else if (arg == "--serial" && i + 1 < argc) {
            serial_path = argv[++i];
        } else {
            std::fprintf(stderr, "Usage: %s [--create-pty | --serial <path>]\n", argv[0]);
            return 2;
        }
    }

    int io_fd = -1;
    int slave_fd = -1;

    if (create_pty) {
        char slave_name[256] = {};
        if (::openpty(&io_fd, &slave_fd, slave_name, nullptr, nullptr) != 0) {
            std::perror("openpty");
            return 1;
        }
        if (!set_raw_tty(io_fd) || !set_raw_tty(slave_fd)) {
            std::perror("tcsetattr");
            ::close(io_fd);
            ::close(slave_fd);
            return 1;
        }

        std::printf("PTY %s\n", slave_name);
        std::fflush(stdout);

        // Wait for test harness to confirm arduino-router opened the slave PTY.
        std::string line;
        if (!std::getline(std::cin, line)) {
            ::close(io_fd);
            ::close(slave_fd);
            return 1;
        }
        ::close(slave_fd);
        slave_fd = -1;
    } else if (!serial_path.empty()) {
        io_fd = ::open(serial_path.c_str(), O_RDWR | O_NOCTTY);
        if (io_fd < 0) {
            std::perror("open serial");
            return 1;
        }
        set_raw_tty(io_fd);
    } else {
        std::fprintf(stderr, "Must specify --create-pty or --serial <path>\n");
        return 2;
    }

    FdTransport transport(io_fd);
    RPCServer server(transport);
    RPCClient client(transport);

    server.bind("add", [](int32_t a, int32_t b) -> int32_t {
        return a + b;
    });
    server.bind("scale_f32", [](float x) -> float {
        return x * 2.5f;
    });
    server.bind("scale_f64", [](double x) -> double {
        return x * 2.5;
    });
    server.bind("echo_bytes", [](MsgPack::bin_t<uint8_t> b) -> MsgPack::bin_t<uint8_t> {
        return b;
    });
    server.bind("echo_i32_array", [](MsgPack::arr_t<int32_t> a) -> MsgPack::arr_t<int32_t> {
        return a;
    });
    server.bind("apply_config", [](BlinkConfig cfg) -> BlinkConfig {
        cfg.k_interval = "interval_ms";
        cfg.k_enabled = "enabled";
        cfg.k_duty = "duty_cycle";
        cfg.interval_ms += 1;
        cfg.enabled = !cfg.enabled;
        return cfg;
    });
    server.bind("notify_ping", [](int32_t delta) -> bool {
        g_notify_sum += delta;
        return true;
    });
    server.bind("get_notify_sum", []() -> int32_t {
        return g_notify_sum;
    });
    server.bind("trigger_host_call", [](MsgPack::str_t host_method, int32_t value) -> bool {
        g_pending_host_method = std::move(host_method);
        g_pending_host_arg = value;
        g_has_pending_host_call = true;
        return true;
    });
    server.bind("get_last_host_reply", []() -> int32_t {
        return g_last_host_reply;
    });

    bool reset_ok = false;
    if (!client.call("$/reset", reset_ok)) {
        std::fprintf(stderr, "rpclite_peer: $/reset failed: code=%d msg=%s\n",
                     client.lastError.code, client.lastError.traceback.c_str());
        ::close(io_fd);
        return 1;
    }

    const char* routes[] = {
        "add",
        "scale_f32",
        "scale_f64",
        "echo_bytes",
        "echo_i32_array",
        "apply_config",
        "notify_ping",
        "get_notify_sum",
        "trigger_host_call",
        "get_last_host_reply",
    };
    for (const char* route : routes) {
        if (!register_route(client, route)) {
            ::close(io_fd);
            return 1;
        }
    }

    std::printf("REGISTERED\n");
    std::fflush(stdout);

    while (!g_stop) {
        if (transport.is_hung_up()) {
            break;
        }
        const bool handled = server.run();
        if (g_has_pending_host_call) {
            g_has_pending_host_call = false;
            int32_t reply = 0;
            if (client.call(g_pending_host_method, reply, g_pending_host_arg)) {
                g_last_host_reply = reply;
            } else {
                std::fprintf(stderr, "rpclite_peer: outbound host call failed: code=%d msg=%s\n",
                             client.lastError.code, client.lastError.traceback.c_str());
                g_last_host_reply = -1;
            }
        }
        if (!handled) {
            ::usleep(1000);
        }
    }

    ::close(io_fd);
    return 0;
}
