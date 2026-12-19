// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "movetool.h"

MoveTool::MoveTool(QObject* parent)
  : AbstractActionTool(parent)
{}

QIcon MoveTool::icon(const QColor& background, bool inEditor) const
{
    Q_UNUSED(inEditor)
    return QIcon(iconPath(background) + "cursor-move.svg");
}

QString MoveTool::name() const
{
    return tr("Move");
}

CaptureTool::Type MoveTool::type() const
{
    return CaptureTool::TYPE_MOVESELECTION;
}

QString MoveTool::description() const
{
    return tr("Move or resize the selection");
}

CaptureTool* MoveTool::copy(QObject* parent)
{
    return new MoveTool(parent);
}

void MoveTool::pressed(CaptureContext& context)
{
    Q_UNUSED(context)
}
