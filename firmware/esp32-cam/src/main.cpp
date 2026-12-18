#include <Arduino.h>
#include <ArduinoJson.h>
#include <WiFi.h>
#include <WiFiClient.h>
#include <WiFiClientSecure.h>
#include <esp_camera.h>
#include <time.h>

#if __has_include("config.h")
#include "config.h"
#else
#include "config.h.example"
#endif

// AI-Thinker ESP32-CAM camera pinout
#define PWDN_GPIO_NUM     32
#define RESET_GPIO_NUM    -1
#define XCLK_GPIO_NUM      0
#define SIOD_GPIO_NUM     26
#define SIOC_GPIO_NUM     27
#define Y9_GPIO_NUM       35
#define Y8_GPIO_NUM       34
#define Y7_GPIO_NUM       39
#define Y6_GPIO_NUM       36
#define Y5_GPIO_NUM       21
#define Y4_GPIO_NUM       19
#define Y3_GPIO_NUM       18
#define Y2_GPIO_NUM        5
#define VSYNC_GPIO_NUM    25
#define HREF_GPIO_NUM     23
#define PCLK_GPIO_NUM     22

static unsigned long lastHeartbeatMs = 0;
static unsigned long lastCaptureMs = 0;
static uint32_t requestSequence = 0;

static void beep(int count, int durationMs, int gapMs = 80) {
    for (int i = 0; i < count; i++) {
        digitalWrite(PIN_BUZZER, HIGH);
        delay(durationMs);
        digitalWrite(PIN_BUZZER, LOW);
        if (i + 1 < count) {
            delay(gapMs);
        }
    }
}

static void indicateSuccess() {
    digitalWrite(PIN_STATUS_LED_RED, LOW);
    digitalWrite(PIN_STATUS_LED_GREEN, HIGH);
    beep(1, 140);
    delay(1200);
    digitalWrite(PIN_STATUS_LED_GREEN, LOW);
}

static void indicateWarning() {
    digitalWrite(PIN_STATUS_LED_GREEN, LOW);
    digitalWrite(PIN_STATUS_LED_RED, HIGH);
    beep(2, 100);
    delay(1000);
    digitalWrite(PIN_STATUS_LED_RED, LOW);
}

static void indicateError() {
    digitalWrite(PIN_STATUS_LED_GREEN, LOW);
    digitalWrite(PIN_STATUS_LED_RED, HIGH);
    beep(3, 180);
    delay(1500);
    digitalWrite(PIN_STATUS_LED_RED, LOW);
}

static bool initCamera() {
    camera_config_t config = {};
    config.ledc_channel = LEDC_CHANNEL_0;
    config.ledc_timer = LEDC_TIMER_0;
    config.pin_d0 = Y2_GPIO_NUM;
    config.pin_d1 = Y3_GPIO_NUM;
    config.pin_d2 = Y4_GPIO_NUM;
    config.pin_d3 = Y5_GPIO_NUM;
    config.pin_d4 = Y6_GPIO_NUM;
    config.pin_d5 = Y7_GPIO_NUM;
    config.pin_d6 = Y8_GPIO_NUM;
    config.pin_d7 = Y9_GPIO_NUM;
    config.pin_xclk = XCLK_GPIO_NUM;
    config.pin_pclk = PCLK_GPIO_NUM;
    config.pin_vsync = VSYNC_GPIO_NUM;
    config.pin_href = HREF_GPIO_NUM;
    config.pin_sccb_sda = SIOD_GPIO_NUM;
    config.pin_sccb_scl = SIOC_GPIO_NUM;
    config.pin_pwdn = PWDN_GPIO_NUM;
    config.pin_reset = RESET_GPIO_NUM;
    config.xclk_freq_hz = 20000000;
    config.pixel_format = PIXFORMAT_JPEG;

    if (psramFound()) {
        config.frame_size = FRAMESIZE_VGA; // 640x480 balanced for face detection
        config.jpeg_quality = 12;
        config.fb_count = 2;
        config.grab_mode = CAMERA_GRAB_LATEST;
    } else {
        config.frame_size = FRAMESIZE_QVGA; // 320x240 fallback
        config.jpeg_quality = 15;
        config.fb_count = 1;
        config.grab_mode = CAMERA_GRAB_WHEN_EMPTY;
    }

    esp_err_t err = esp_camera_init(&config);
    if (err != ESP_OK) {
        Serial.printf("[CAM] Init failed with error 0x%x\n", err);
        return false;
    }

    sensor_t* sensor = esp_camera_sensor_get();
    if (sensor != nullptr) {
        sensor->set_whitebal(sensor, 1);
        sensor->set_awb_gain(sensor, 1);
        sensor->set_exposure_ctrl(sensor, 1);
        sensor->set_aec2(sensor, 1);
        sensor->set_gain_ctrl(sensor, 1);
    }

    Serial.println("[CAM] OV2640 initialized successfully");
    return true;
}

static bool connectWifi() {
    if (WiFi.status() == WL_CONNECTED) {
        return true;
    }

    Serial.printf("[WIFI] Connecting to %s", WIFI_SSID);
    WiFi.mode(WIFI_STA);
    WiFi.begin(WIFI_SSID, WIFI_PASSWORD);

    unsigned long start = millis();
    while (WiFi.status() != WL_CONNECTED && millis() - start < 20000) {
        delay(500);
        Serial.print(".");
    }
    Serial.println();

    if (WiFi.status() == WL_CONNECTED) {
        Serial.printf("[WIFI] Connected! IP: %s\n", WiFi.localIP().toString().c_str());
        return true;
    }

    Serial.println("[WIFI] Connection failed");
    return false;
}

static bool syncNtpTime() {
    configTime(GMT_OFFSET_SEC, DAYLIGHT_OFFSET_SEC, NTP_SERVER_1, NTP_SERVER_2);
    struct tm timeinfo;
    for (int i = 0; i < 15; i++) {
        if (getLocalTime(&timeinfo, 1000)) {
            Serial.printf("[NTP] Time synced: %04d-%02d-%02d %02d:%02d:%02d%s\n",
                          timeinfo.tm_year + 1900, timeinfo.tm_mon + 1, timeinfo.tm_mday,
                          timeinfo.tm_hour, timeinfo.tm_min, timeinfo.tm_sec, TIMEZONE_OFFSET_STR);
            return true;
        }
    }
    Serial.println("[NTP] Failed to synchronize time");
    return false;
}

static String currentIsoTimestamp() {
    struct tm timeinfo;
    if (!getLocalTime(&timeinfo, 1000)) {
        return "";
    }
    char buf[40];
    snprintf(buf, sizeof(buf), "%04d-%02d-%02dT%02d:%02d:%02d%s",
             timeinfo.tm_year + 1900, timeinfo.tm_mon + 1, timeinfo.tm_mday,
             timeinfo.tm_hour, timeinfo.tm_min, timeinfo.tm_sec, TIMEZONE_OFFSET_STR);
    return String(buf);
}

static String readHttpResponseBody(Client& client, int& statusCode) {
    statusCode = 0;
    unsigned long start = millis();
    while (!client.available() && millis() - start < HTTP_TIMEOUT_MS) {
        delay(10);
    }
    if (!client.available()) {
        return "";
    }

    String statusLine = client.readStringUntil('\n');
    int firstSpace = statusLine.indexOf(' ');
    if (firstSpace > 0) {
        statusCode = statusLine.substring(firstSpace + 1).toInt();
    }

    // Skip headers
    while (client.connected() || client.available()) {
        String line = client.readStringUntil('\n');
        if (line == "\r" || line.length() == 0) {
            break;
        }
    }

    String body;
    while (client.available()) {
        body += (char)client.read();
    }
    return body;
}

static void sendHeartbeat() {
    if (!connectWifi()) {
        return;
    }

    WiFiClient plainClient;
    WiFiClientSecure secureClient;
    Client* client = nullptr;

    if (SERVER_USE_HTTPS) {
        if (ROOT_CA_CERT != nullptr) {
            secureClient.setCACert(ROOT_CA_CERT);
        } else {
            secureClient.setInsecure();
        }
        client = &secureClient;
    } else {
        client = &plainClient;
    }

    if (!client->connect(SERVER_HOST, SERVER_PORT)) {
        Serial.println("[HEARTBEAT] Failed to connect to server");
        return;
    }

    JsonDocument doc;
    doc["device_id"] = DEVICE_ID;
    doc["firmware_version"] = FIRMWARE_VERSION;
    doc["ip_address"] = WiFi.localIP().toString();
    doc["rssi"] = WiFi.RSSI();
    doc["free_heap"] = ESP.getFreeHeap();

    String payload;
    serializeJson(doc, payload);

    client->printf("POST %s HTTP/1.1\r\n", HEARTBEAT_ENDPOINT);
    client->printf("Host: %s:%d\r\n", SERVER_HOST, SERVER_PORT);
    client->println("Content-Type: application/json");
    client->println("Accept: application/json");
    client->printf("X-Device-Key: %s\r\n", DEVICE_API_KEY);
    client->printf("Content-Length: %u\r\n", payload.length());
    client->println("Connection: close\r\n");
    client->print(payload);

    int statusCode = 0;
    String body = readHttpResponseBody(*client, statusCode);
    client->stop();

    Serial.printf("[HEARTBEAT] HTTP %d: %s\n", statusCode, body.c_str());
}

static void captureAndSendAttendance() {
    if (!connectWifi()) {
        indicateError();
        return;
    }

    String timestamp = currentIsoTimestamp();
    if (timestamp.isEmpty()) {
        Serial.println("[ATTENDANCE] Clock not synced; retrying NTP...");
        if (!syncNtpTime()) {
            indicateError();
            return;
        }
        timestamp = currentIsoTimestamp();
    }

    // Brief low-power flash assist for dark environments
    digitalWrite(PIN_FLASH_LED, HIGH);
    delay(120);
    camera_fb_t* fb = esp_camera_fb_get();
    digitalWrite(PIN_FLASH_LED, LOW);

    if (!fb) {
        Serial.println("[CAM] Frame capture failed");
        indicateError();
        return;
    }

    Serial.printf("[CAM] Captured JPEG (%u bytes)\n", fb->len);

    WiFiClient plainClient;
    WiFiClientSecure secureClient;
    Client* client = nullptr;

    if (SERVER_USE_HTTPS) {
        if (ROOT_CA_CERT != nullptr) {
            secureClient.setCACert(ROOT_CA_CERT);
        } else {
            secureClient.setInsecure();
        }
        client = &secureClient;
    } else {
        client = &plainClient;
    }

    if (!client->connect(SERVER_HOST, SERVER_PORT)) {
        Serial.println("[HTTP] Connection to backend failed");
        esp_camera_fb_return(fb);
        indicateError();
        return;
    }

    String boundary = "----ESP32CamAttendanceBoundary9f8c2a";
    String idempotencyKey = String(DEVICE_ID) + "-" + String((unsigned long)time(nullptr)) + "-" + String(++requestSequence);

    String partDevice = "--" + boundary + "\r\n"
        "Content-Disposition: form-data; name=\"device_id\"\r\n\r\n"
        + String(DEVICE_ID) + "\r\n";

    String partTimestamp = "--" + boundary + "\r\n"
        "Content-Disposition: form-data; name=\"timestamp\"\r\n\r\n"
        + timestamp + "\r\n";

    String partImageHeader = "--" + boundary + "\r\n"
        "Content-Disposition: form-data; name=\"image\"; filename=\"capture.jpg\"\r\n"
        "Content-Type: image/jpeg\r\n\r\n";

    String partFooter = "\r\n--" + boundary + "--\r\n";

    size_t contentLength = partDevice.length() + partTimestamp.length() + partImageHeader.length() + fb->len + partFooter.length();

    client->printf("POST %s HTTP/1.1\r\n", ATTENDANCE_ENDPOINT);
    client->printf("Host: %s:%d\r\n", SERVER_HOST, SERVER_PORT);
    client->println("Accept: application/json");
    client->printf("X-Device-Key: %s\r\n", DEVICE_API_KEY);
    client->printf("X-Idempotency-Key: %s\r\n", idempotencyKey.c_str());
    client->printf("Content-Type: multipart/form-data; boundary=%s\r\n", boundary.c_str());
    client->printf("Content-Length: %u\r\n", contentLength);
    client->println("Connection: close\r\n");

    client->print(partDevice);
    client->print(partTimestamp);
    client->print(partImageHeader);

    // Stream JPEG buffer in 4 KB chunks
    const size_t chunkSize = 4096;
    size_t remaining = fb->len;
    const uint8_t* ptr = fb->buf;
    while (remaining > 0) {
        size_t toWrite = remaining > chunkSize ? chunkSize : remaining;
        size_t written = client->write(ptr, toWrite);
        if (written == 0) {
            break;
        }
        ptr += written;
        remaining -= written;
    }
    client->print(partFooter);
    esp_camera_fb_return(fb);

    int statusCode = 0;
    String body = readHttpResponseBody(*client, statusCode);
    client->stop();

    Serial.printf("[ATTENDANCE] HTTP %d -> %s\n", statusCode, body.c_str());

    JsonDocument resp;
    DeserializationError err = deserializeJson(resp, body);
    if (!err && resp["success"].as<bool>()) {
        const char* userName = resp["data"]["user_name"] | "Unknown";
        const char* attendanceType = resp["data"]["attendance_type"] | "check_in";
        const char* status = resp["status"] | "present";
        Serial.printf("[ATTENDANCE] OK: %s (%s / %s)\n", userName, attendanceType, status);
        indicateSuccess();
    } else if (!err && (statusCode == 409 || statusCode == 422)) {
        const char* message = resp["message"] | "Rejected";
        Serial.printf("[ATTENDANCE] WARN: %s\n", message);
        indicateWarning();
    } else {
        indicateError();
    }
}

void setup() {
    Serial.begin(115200);
    Serial.println("\n=== Smart Attendance ESP32-CAM Boot ===");

    pinMode(PIN_TRIGGER_BUTTON, INPUT_PULLUP);
    pinMode(PIN_STATUS_LED_GREEN, OUTPUT);
    pinMode(PIN_STATUS_LED_RED, OUTPUT);
    pinMode(PIN_BUZZER, OUTPUT);
    pinMode(PIN_FLASH_LED, OUTPUT);

    digitalWrite(PIN_STATUS_LED_GREEN, LOW);
    digitalWrite(PIN_STATUS_LED_RED, LOW);
    digitalWrite(PIN_BUZZER, LOW);
    digitalWrite(PIN_FLASH_LED, LOW);

    if (!initCamera()) {
        indicateError();
        delay(5000);
        ESP.restart();
    }

    if (connectWifi()) {
        syncNtpTime();
        sendHeartbeat();
        lastHeartbeatMs = millis();
    }
}

void loop() {
    unsigned long now = millis();

    // Periodic device heartbeat
    if (now - lastHeartbeatMs >= HEARTBEAT_INTERVAL_MS) {
        sendHeartbeat();
        lastHeartbeatMs = now;
    }

    // Trigger via physical button / PIR sensor or 'c' on Serial Monitor
    bool buttonPressed = digitalRead(PIN_TRIGGER_BUTTON) == LOW;
    bool serialTrigger = Serial.available() > 0 && Serial.read() == 'c';

    if ((buttonPressed || serialTrigger) && (now - lastCaptureMs >= CAPTURE_COOLDOWN_MS)) {
        lastCaptureMs = now;
        captureAndSendAttendance();
    }

    delay(40);
}
