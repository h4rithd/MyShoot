// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors

#pragma once

#include "utils/desktopinfo.h"

#include <QEvent>
#include <QList>
#include <QObject>
#include <QPixmap>
#include <QScreen>

class QEventLoop;
class QWidget;
class MonitorPreview;

class ScreenGrabber : public QObject
{
    Q_OBJECT
public:
    explicit ScreenGrabber(QObject* parent = nullptr);
    QPixmap grabEntireDesktop(bool& ok, int preSelectedMonitor = -1);
    QScreen* getSelectedScreen() const;

protected:
    bool eventFilter(QObject* obj, QEvent* event) override;

private:
    QWidget* createMonitorPreviews(const QList<QPixmap>& perMonitor);
    int runMonitorSelection(const QList<QPixmap>& perMonitor);
    void cancelMonitorSelection();
    void moveHighlightedMonitorPreview(int offset);
    int previewIndexForMonitor(int monitorIndex) const;
    void selectHighlightedMonitorPreview();
    void selectMonitor(int monitorIndex);
    void setHighlightedMonitorPreview(int previewIndex);
#if defined(Q_OS_MACOS) || defined(Q_OS_WIN)
    static QPixmap grabScreen(QScreen* screen);
#else
    enum class PortalStatus
    {
        Success,
        Unavailable,
        Failed
    };
    PortalStatus freeDesktopPortal(QPixmap& res, QString& errorDetail);
    QPixmap unixScreenshot(bool& ok);
    QPixmap x11LegacyScreenshot();
    QPixmap selectMonitorAndCrop(const QPixmap& fullScreenshot, bool& ok);
    QPixmap cropToMonitor(const QPixmap& fullScreenshot, int monitorIndex);

    DesktopInfo m_info;
#endif
    int m_selectedMonitor;
    int m_highlightedMonitorPreview;
    QList<MonitorPreview*> m_monitorPreviews;
    QEventLoop* m_monitorSelectionLoop;
    bool m_userCancelled;
    static bool m_monitorSelectionActive;
};
