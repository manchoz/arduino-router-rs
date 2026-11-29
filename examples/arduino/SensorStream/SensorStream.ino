/*
  SensorStream

  Companion Arduino sketch for:
    cargo run --example sensor_stream

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Periodically samples analog pin A0 and pushes (uptime_ms, raw, volts) to
  the `sensor/reading` handler provided by the Rust ManagedClient.
*/

#include <Arduino_RouterBridge.h>

const int SENSOR_PIN = A0;
const unsigned long SAMPLE_INTERVAL_MS = 1000;
unsigned long lastSampleMs = 0;

void setup() {
  Bridge.begin();
}

void loop() {
  unsigned long now = millis();
  if (now - lastSampleMs < SAMPLE_INTERVAL_MS) {
    return;
  }
  lastSampleMs = now;

  int raw = analogRead(SENSOR_PIN);
  float volts = (raw * 3.3f) / 1023.0f;

  // Fire-and-forget notification to the Rust `sensor/reading` handler.
  // Note: `float` encodes as MessagePack f32 (matches Rust `f32`).
  Bridge.notify("sensor/reading", (uint32_t)now, raw, volts);
}
