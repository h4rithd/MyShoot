// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors
//
// The core controller of MyShoot. The class keeps its upstream name
// ("Flameshot") to make it easy to follow and credit the original code.

#pragma once

#include "core/capturerequest.h"
#include "widgets/capture/capturewidget.h"

#include <QObject>
#include <QPointer>
#include <QVersionNumber>
#include <QWindow>

class ConfigWindow;
class QWidget;
#if defined(MYSHOOT_USE_QHOTKEY)
class QHotkey;
#endif

enum ErrCode : uint8_t
{
    E_OK = 0,
    E_GENERAL,
    E_ABORTED,
    E_DBUSCONN,
    E_SIG_BASE = 128,
    E_SIGINT = E_SIG_BASE + 2,
    E_SIGTERM = E_SIG_BASE + 15,
};

class Flameshot : public QObject
{
    Q_OBJECT

public:
    enum Origin
    {
        CLI,
        DAEMON
    };

    static Flameshot* instance();

    // Every MyShoot capture ends in the clipboard, never on disk.
    static CaptureRequest clipboardRequest(uint delay = 0);

public slots:
    CaptureWidget* gui(const CaptureRequest& req = clipboardRequest());
    void config();


public:
    static void setOrigin(Origin origin);
    static Origin origin();
    void registerGlobalHotkey();

signals:
    void captureTaken(QPixmap p);
    void captureFailed();

public slots:
    void requestCapture(const CaptureRequest& request);
    void exportCapture(const QPixmap& p,
                       QRect& selection,
                       const CaptureRequest& req);

private:
    Flameshot();
    bool resolveAnyConfigErrors();

    static Origin m_origin;

    QPointer<CaptureWidget> m_captureWindow;
    QPointer<ConfigWindow> m_configWindow;

#if defined(Q_OS_MACOS)
public:
    void showDockIcon(QWidget* window);

private:
    void onWindowVisibilityChanged(QWindow::Visibility newVisibility);
    int m_dockIconVisibleCount = 0;
#endif

#if defined(MYSHOOT_USE_QHOTKEY)
    QHotkey* m_hotkeyCapture;
#endif
};
