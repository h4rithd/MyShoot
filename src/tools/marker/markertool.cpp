// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Harith Dilshan (h4rithd)

#include "markertool.h"

#include <QPainter>

namespace {
// The marker is always much wider than the pen at the same size setting.
constexpr int kExtraWidth = 12;
constexpr qreal kOpacity = 0.4;

QPen markerPen(const QColor& color, int width)
{
    return QPen(color, width, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
}
} // namespace

MarkerTool::MarkerTool(QObject* parent)
  : AbstractPathTool(parent)
{}

QIcon MarkerTool::icon(const QColor& background, bool inEditor) const
{
    Q_UNUSED(inEditor)
    return QIcon(iconPath(background) + "marker.svg");
}

QString MarkerTool::name() const
{
    return tr("Marker");
}

CaptureTool::Type MarkerTool::type() const
{
    return CaptureTool::TYPE_MARKER;
}

QString MarkerTool::description() const
{
    return tr("Marker");
}

QRect MarkerTool::mousePreviewRect(const CaptureContext& context) const
{
    const int width = context.toolSize + kExtraWidth + 2;
    QRect rect(0, 0, width, width);
    rect.moveCenter(context.mousePos);
    return rect;
}

CaptureTool* MarkerTool::copy(QObject* parent)
{
    auto* tool = new MarkerTool(parent);
    copyParams(this, tool);
    return tool;
}

void MarkerTool::process(QPainter& painter, const QPixmap& pixmap)
{
    Q_UNUSED(pixmap)
    painter.save();
    painter.setOpacity(kOpacity);
    painter.setPen(markerPen(m_color, AbstractPathTool::size()));
    // One polyline (not one segment at a time) so overlaps don't darken.
    painter.drawPolyline(m_points.data(), static_cast<int>(m_points.size()));
    painter.restore();
}

void MarkerTool::paintMousePreview(QPainter& painter,
                                   const CaptureContext& context)
{
    painter.save();
    painter.setOpacity(kOpacity);
    painter.setPen(markerPen(context.color, context.toolSize + kExtraWidth));
    painter.drawLine(context.mousePos, context.mousePos);
    painter.restore();
}

void MarkerTool::drawStart(const CaptureContext& context)
{
    m_color = context.color;
    onSizeChanged(context.toolSize);
    m_points.append(context.mousePos);
    m_pathArea.setTopLeft(context.mousePos);
    m_pathArea.setBottomRight(context.mousePos);
}

void MarkerTool::onSizeChanged(int size)
{
    AbstractPathTool::onSizeChanged(size + kExtraWidth);
}

int MarkerTool::size() const
{
    return qMax(1, AbstractPathTool::size() - kExtraWidth);
}

void MarkerTool::pressed(CaptureContext& context)
{
    Q_UNUSED(context)
}
