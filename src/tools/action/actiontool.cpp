// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "actiontool.h"

ActionTool::ActionTool(CaptureTool::Type type, QObject* parent)
  : AbstractActionTool(parent)
  , m_type(type)
{}

bool ActionTool::closeOnButtonPressed() const
{
    return m_type != CaptureTool::TYPE_UNDO;
}

QIcon ActionTool::icon(const QColor& background, bool inEditor) const
{
    Q_UNUSED(inEditor)
    const char* file = "content-copy.svg";
    switch (m_type) {
        case CaptureTool::TYPE_UNDO:
            file = "undo-variant.svg";
            break;
        case CaptureTool::TYPE_PIN:
            file = "pin.svg";
            break;
        case CaptureTool::TYPE_SAVE:
            file = "content-save.svg";
            break;
        default:
            break;
    }
    return QIcon(iconPath(background) + QLatin1String(file));
}

QString ActionTool::name() const
{
    switch (m_type) {
        case CaptureTool::TYPE_UNDO:
            return tr("Undo");
        case CaptureTool::TYPE_PIN:
            return tr("Pin to screen");
        case CaptureTool::TYPE_SAVE:
            return tr("Save");
        default:
            return tr("Copy");
    }
}

QString ActionTool::description() const
{
    return name();
}

CaptureTool* ActionTool::copy(QObject* parent)
{
    return new ActionTool(m_type, parent);
}

void ActionTool::pressed(CaptureContext& context)
{
    Q_UNUSED(context)
    switch (m_type) {
        case CaptureTool::TYPE_UNDO:
            emit requestAction(REQ_UNDO);
            break;
        case CaptureTool::TYPE_PIN:
            emit requestAction(REQ_PIN);
            break;
        case CaptureTool::TYPE_SAVE:
            emit requestAction(REQ_SAVE);
            break;
        default:
            emit requestAction(REQ_COPY);
            break;
    }
}
