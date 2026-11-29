/*
  ProvideHandler

  Companion Arduino sketch for:
    cargo run --example provide_handler

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Periodically calls `math/add` and `math/div` exposed by the Rust ManagedClient
  and prints the responses to the virtual serial Monitor.
*/

#include <Arduino_RouterBridge.h>

unsigned long lastCallMs = 0;
const unsigned long CALL_INTERVAL_MS = 2000;

void setup() {
  Bridge.begin();
  Monitor.begin();
  Monitor.println("ProvideHandler sketch ready.");
}

void loop() {
  unsigned long now = millis();
  if (now - lastCallMs < CALL_INTERVAL_MS) {
    return;
  }
  lastCallMs = now;

  int sum = 0;
  if (Bridge.call("math/add", 20, 22).result(sum)) {
    Monitor.print("math/add(20, 22) = ");
    Monitor.println(sum);
  } else {
    Monitor.println("math/add failed (is `provide_handler` running?)");
  }

  double quotient = 0.0;
  if (Bridge.call("math/div", 22.0, 7.0).result(quotient)) {
    Monitor.print("math/div(22.0, 7.0) = ");
    Monitor.println(quotient, 4);
  } else {
    Monitor.println("math/div failed");
  }
}
