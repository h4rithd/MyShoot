// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#pragma once

#include <QByteArray>
#include <QObject>

class QPixmap;
class TrayIcon;

// The background part of MyShoot: hosts the tray icon, keeps the last
// capture on the clipboard and answers a second launch of the app.
class Daemon : public QObject
{
    Q_OBJECT
public:
    static void start();
    static Daemon* instance();
    static void copyToClipboard(const QPixmap& capture);

    void sendTrayNotification(const QString& text,
                              const QString& title = QStringLiteral("MyShoot"),
                              int timeout = 5000);

public slots:
    // Launching MyShoot again while it runs sends "capture".
    void messageReceivedFromSecondaryInstance(const QByteArray& message);

private:
    Daemon();
    void enableTrayIcon(bool enable);

    TrayIcon* m_trayIcon = nullptr;
    static Daemon* m_instance;
};
