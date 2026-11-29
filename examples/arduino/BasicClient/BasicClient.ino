/*
  BasicClient

  Companion Arduino sketch for:
    cargo run --example basic_client

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Exposes `ping` and `status/led` RPC methods to the Linux host.
*/

#include <Arduino_RouterBridge.h>

String handlePing() {
  return String("pong");
}

void handleStatusLed(bool on) {
  // LED_BUILTIN is active-low on UNO Q and VENTUNO Q (LOW = on, HIGH = off).
  digitalWrite(LED_BUILTIN, on ? LOW : HIGH);
}

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  digitalWrite(LED_BUILTIN, HIGH);

  Bridge.begin();
  Bridge.provide("ping", handlePing);
  Bridge.provide("status/led", handleStatusLed);
}

void loop() {
  delay(100);
}
