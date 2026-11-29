/*
  LedBlink

  Companion Arduino sketch for:
    cargo run --example led_blink

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Exposes `led/set` and `led/get` so the Rust host can control LED_BUILTIN
  and query its current state.
*/

#include <Arduino_RouterBridge.h>

bool ledState = false;

void setLed(bool on) {
  ledState = on;
  // LED_BUILTIN is active-low on UNO Q and VENTUNO Q (LOW = on, HIGH = off).
  digitalWrite(LED_BUILTIN, ledState ? LOW : HIGH);
}

bool getLed() {
  return ledState;
}

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  digitalWrite(LED_BUILTIN, HIGH);

  Bridge.begin();
  Bridge.provide("led/set", setLed);
  Bridge.provide("led/get", getLed);
}

void loop() {
  delay(100);
}
