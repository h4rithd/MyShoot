#include <QSystemTrayIcon>

#pragma once

class QAction;

class TrayIcon : public QSystemTrayIcon
{
    Q_OBJECT
public:
    TrayIcon(QObject* parent = nullptr);
    virtual ~TrayIcon();


private:
    void initTrayIcon();
    void initMenu();
    void initScreenMenu();
    void updateCaptureActionShortcut();

    void startGuiCapture();
    void startGuiCaptureOnScreen(int screenIndex);

    QMenu* m_menu;
    QMenu* m_screenMenu;
    QAction* m_captureAction;
    QAction* m_configAction;
};
