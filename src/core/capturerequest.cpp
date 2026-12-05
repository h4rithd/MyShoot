// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#include "capturerequest.h"

CaptureRequest::CaptureRequest(CaptureMode mode,
                               uint delay,
                               ExportTask tasks)
  : m_mode(mode)
  , m_delay(delay)
  , m_tasks(tasks)
{}

CaptureRequest::CaptureMode CaptureRequest::captureMode() const
{
    return m_mode;
}

uint CaptureRequest::delay() const
{
    return m_delay;
}

CaptureRequest::ExportTask CaptureRequest::tasks() const
{
    return m_tasks;
}

QRect CaptureRequest::initialSelection() const
{
    return m_initialSelection;
}

void CaptureRequest::addTask(ExportTask task)
{
    m_tasks = static_cast<ExportTask>(m_tasks | task);
}

void CaptureRequest::removeTask(ExportTask task)
{
    m_tasks = static_cast<ExportTask>(m_tasks & ~task);
}

void CaptureRequest::setInitialSelection(const QRect& selection)
{
    m_initialSelection = selection;
}

void CaptureRequest::setSelectedMonitor(int monitorIndex)
{
    m_selectedMonitor = monitorIndex;
    m_hasSelectedMonitor = true;
}

int CaptureRequest::selectedMonitor() const
{
    return m_selectedMonitor;
}

bool CaptureRequest::hasSelectedMonitor() const
{
    return m_hasSelectedMonitor;
}
