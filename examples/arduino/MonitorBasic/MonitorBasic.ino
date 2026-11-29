/*
  MonitorBasic

  Companion Arduino sketch for:
    cargo run --example monitor

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Reads incoming lines from the virtual serial Monitor and replies back.
*/

#include <Arduino_RouterBridge.h>

void setup() {
  Bridge.begin();
  Monitor.begin();
  Monitor.println("MonitorBasic ready.");
}

void loop() {
  if (Monitor.available()) {
    String line = Monitor.readStringUntil('\n');
    line.trim();
    if (line.length() > 0) {
      Monitor.print("MCU received: ");
      Monitor.println(line);
    }
  }
  delay(10);
}
