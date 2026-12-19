// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)
//
// The core controller of MyShoot: starts captures, delivers the result
// (clipboard, file, pin) and opens the settings window.

#pragma once

#include "core/capturerequest.h"
#include "widgets/capture/capturewidget.h"

#include <QObject>
#include <QPointer>

class ConfigWindow;
#if defined(MYSHOOT_USE_QHOTKEY)
class QHotkey;
#endif

enum ErrCode : uint8_t
{
    E_OK = 0,
    E_GENERAL,
    E_ABORTED,
    E_SIG_BASE = 128,
    E_SIGINT = E_SIG_BASE + 2,
    E_SIGTERM = E_SIG_BASE + 15,
};

class Controller : public QObject
{
    Q_OBJECT

public:
    static Controller* instance();
    static CaptureRequest clipboardRequest(uint delay = 0);

    void registerGlobalHotkey();

public slots:
    CaptureWidget* gui(const CaptureRequest& req = clipboardRequest());
    void config();
    void openScreenshotFolder();
    void requestCapture(const CaptureRequest& request);
    void exportCapture(const QPixmap& p,
                       QRect& selection,
                       const CaptureRequest& req);

signals:
    void captureTaken(QPixmap p);
    void captureFailed();

private:
    Controller();
    bool resolveAnyConfigErrors();

    QPointer<CaptureWidget> m_captureWindow;
    QPointer<ConfigWindow> m_configWindow;
    QString m_lastSavedFile;

#if defined(MYSHOOT_USE_QHOTKEY)
    QHotkey* m_hotkeyCapture;
#endif
};
