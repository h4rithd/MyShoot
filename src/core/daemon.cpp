// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "daemon.h"
#include "core/controller.h"
#include "utils/confighandler.h"
#include "utils/globalvalues.h"
#include "utils/screenshotsaver.h"
#include "widgets/trayicon.h"

#include <QApplication>
#include <QDataStream>
#include <QIcon>
#include <QPixmap>

Daemon* Daemon::m_instance = nullptr;

Daemon::Daemon()
{
    connect(ConfigHandler::getInstance(),
            &ConfigHandler::fileChanged,
            this,
            [this]() { enableTrayIcon(!ConfigHandler().disabledTrayIcon()); });
}

void Daemon::start()
{
    if (!m_instance) {
        m_instance = new Daemon();
        // The tray icon calls Daemon::instance(), so create it afterwards.
        m_instance->enableTrayIcon(!ConfigHandler().disabledTrayIcon());
        qApp->setQuitOnLastWindowClosed(false);
    }
}

Daemon* Daemon::instance()
{
    return m_instance;
}

void Daemon::copyToClipboard(const QPixmap& capture)
{
    // The daemon process owns the clipboard data, so it stays available
    // after the capture window has closed (this matters on X11).
    saveToClipboard(capture);
}

void Daemon::sendTrayNotification(const QString& text,
                                  const QString& title,
                                  int timeout)
{
    if (m_trayIcon) {
        m_trayIcon->showMessage(
          title, text, QIcon(GlobalValues::iconPath()), timeout);
    }
}

void Daemon::enableTrayIcon(bool enable)
{
    if (enable) {
        if (m_trayIcon == nullptr) {
            m_trayIcon = new TrayIcon();
        } else {
            m_trayIcon->show();
        }
    } else if (m_trayIcon) {
        m_trayIcon->hide();
    }
}

void Daemon::messageReceivedFromSecondaryInstance(const QByteArray& message)
{
    // The only message is "capture". Anything else is ignored, so another
    // local process cannot make MyShoot do more than start a capture.
    QDataStream stream(message);
    QString command;
    stream >> command;
    if (stream.status() == QDataStream::Ok &&
        command == QStringLiteral("capture")) {
        Controller::instance()->gui();
    }
}
