/*
  MonitorEcho

  Companion Arduino sketch for:
    cargo run --example monitor_echo

  Works on Arduino UNO Q and Arduino VENTUNO Q using Arduino_RouterBridge.
  Interactive command console over the virtual serial Monitor:
    - ping     -> replies "pong"
    - led on   -> turns LED_BUILTIN on
    - led off  -> turns LED_BUILTIN off
    - status   -> prints uptime and LED state
    - anything else -> echoes the input back
*/

#include <Arduino_RouterBridge.h>

bool ledState = false;

void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
  // LED_BUILTIN is active-low on UNO Q and VENTUNO Q (LOW = on, HIGH = off).
  digitalWrite(LED_BUILTIN, HIGH);

  Bridge.begin();
  Monitor.begin();
  Monitor.println("MonitorEcho ready. Commands: ping, led on, led off, status");
}

void loop() {
  if (!Monitor.available()) {
    delay(10);
    return;
  }

  String cmd = Monitor.readStringUntil('\n');
  cmd.trim();
  if (cmd.length() == 0) {
    return;
  }

  if (cmd == "ping") {
    Monitor.println("pong");
  } else if (cmd == "led on") {
    ledState = true;
    digitalWrite(LED_BUILTIN, LOW);
    Monitor.println("LED is ON");
  } else if (cmd == "led off") {
    ledState = false;
    digitalWrite(LED_BUILTIN, HIGH);
    Monitor.println("LED is OFF");
  } else if (cmd == "status") {
    Monitor.print("uptime=");
    Monitor.print(millis());
    Monitor.print("ms led=");
    Monitor.println(ledState ? "ON" : "OFF");
  } else {
    Monitor.print("echo: ");
    Monitor.println(cmd);
  }
}
