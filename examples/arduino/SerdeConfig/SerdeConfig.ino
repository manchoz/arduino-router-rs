/*
  SerdeConfig

  Companion Arduino sketch for:
    cargo run --example serde_config --features serde

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Demonstrates passing a typed struct between Rust (`Serde<BlinkConfig>`) and
  Arduino C++ (`MSGPACK_DEFINE_MAP`) to dynamically configure LED_BUILTIN blinking.
*/

#include <Arduino_RouterBridge.h>

// Arduino's MsgPack library requires explicit key/value pairs in MSGPACK_DEFINE_MAP.
struct BlinkConfig {
  MsgPack::str_t k_interval { "interval_ms" };
  uint32_t interval_ms { 500 };
  MsgPack::str_t k_enabled { "enabled" };
  bool enabled { true };
  MsgPack::str_t k_duty { "duty_cycle" };
  float duty_cycle { 0.5f };

  MSGPACK_DEFINE_MAP(k_interval, interval_ms, k_enabled, enabled, k_duty, duty_cycle);
};

BlinkConfig currentConfig;
unsigned long lastToggleMs = 0;
bool ledOn = false;

void writeLed(bool on) {
  // LED_BUILTIN is active-low on UNO Q and VENTUNO Q (LOW = on, HIGH = off).
  ledOn = on;
  digitalWrite(LED_BUILTIN, on ? LOW : HIGH);
}

BlinkConfig getConfig() {
  return currentConfig;
}

BlinkConfig setConfig(BlinkConfig cfg) {
  cfg.k_interval = "interval_ms";
  cfg.k_enabled = "enabled";
  cfg.k_duty = "duty_cycle";

  if (cfg.interval_ms < 50) {
    cfg.interval_ms = 50;
  }
  if (cfg.duty_cycle < 0.0f) {
    cfg.duty_cycle = 0.0f;
  } else if (cfg.duty_cycle > 1.0f) {
    cfg.duty_cycle = 1.0f;
  }
  currentConfig = cfg;

  if (!currentConfig.enabled || currentConfig.duty_cycle <= 0.0f) {
    writeLed(false);
  } else if (currentConfig.duty_cycle >= 1.0f) {
    writeLed(true);
  }
  return currentConfig;
}

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  writeLed(false);

  Bridge.begin();
  // Use provide_safe so callbacks run on the loop() thread and never race on currentConfig.
  Bridge.provide_safe("config/get", getConfig);
  Bridge.provide_safe("config/set", setConfig);
}

void loop() {
  if (!currentConfig.enabled || currentConfig.duty_cycle <= 0.0f) {
    if (ledOn) {
      writeLed(false);
    }
    delay(5);
    return;
  }

  if (currentConfig.duty_cycle >= 1.0f) {
    if (!ledOn) {
      writeLed(true);
    }
    delay(5);
    return;
  }

  unsigned long now = millis();
  unsigned long phaseMs = ledOn
    ? (unsigned long)(currentConfig.interval_ms * currentConfig.duty_cycle)
    : (unsigned long)(currentConfig.interval_ms * (1.0f - currentConfig.duty_cycle));

  if (now - lastToggleMs >= phaseMs) {
    lastToggleMs = now;
    writeLed(!ledOn);
  }
}
