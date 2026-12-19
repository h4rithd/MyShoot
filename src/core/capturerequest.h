// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include <QRect>

// A capture request. MyShoot only has one kind: an interactive (graphical)
// capture. The result always goes to the clipboard; Save and Pin add to that.
class CaptureRequest
{
public:
    enum CaptureMode
    {
        GRAPHICAL_MODE,
    };

    enum ExportTask
    {
        NO_TASK = 0,
        COPY = 1,
        SAVE = 2,
        PIN = 4,
    };

    CaptureRequest(CaptureMode mode,
                   uint delay = 0,
                   ExportTask tasks = NO_TASK);

    uint delay() const;
    CaptureMode captureMode() const;
    ExportTask tasks() const;
    QRect initialSelection() const;

    void addTask(ExportTask task);
    void removeTask(ExportTask task);
    void setInitialSelection(const QRect& selection);
    void setSelectedMonitor(int monitorIndex);
    int selectedMonitor() const;
    bool hasSelectedMonitor() const;

private:
    CaptureMode m_mode;
    uint m_delay;
    ExportTask m_tasks;
    QRect m_initialSelection;
    int m_selectedMonitor = -1;
    bool m_hasSelectedMonitor = false;
};

using eTask = CaptureRequest::ExportTask;

inline eTask operator&(const eTask& a, const eTask& b)
{
    return static_cast<eTask>(static_cast<int>(a) & static_cast<int>(b));
}
