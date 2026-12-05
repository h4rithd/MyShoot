// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include "capturetoolbutton.h"
#include <QObject>
#include <QPointer>
#include <QRect>
#include <QVector>

class QWidget;

/**
 * Lays the tool buttons (and colour dots) out as a single floating "dock":
 * one rounded, dark bar placed under the selection, above it when there is
 * no room below, or inside the selection as a last resort.
 */
class ButtonHandler : public QObject
{
    Q_OBJECT
public:
    explicit ButtonHandler(QObject* parent = nullptr);

    bool isVisible() const;
    bool buttonsAreInside() const;
    size_t size() const;

    void setButtons(const QVector<CaptureToolButton*>&);
    void setExtraWidgets(const QVector<QWidget*>&);
    bool contains(const QPoint& p) const;
    void updateScreenRegions(const QVector<QRect>& rects);
    void updateScreenRegions(const QRect& rect);

public slots:
    void updatePosition(const QRect& selection);
    void hide();
    void show();

private:
    QRect regionFor(const QRect& selection) const;
    QSize dockSize() const;

    QVector<CaptureToolButton*> m_vectorButtons;
    QVector<QWidget*> m_extraWidgets;
    QVector<QRect> m_screenRegions;
    QPointer<QWidget> m_background;
    QPointer<QWidget> m_separator;
    QRect m_dockRect;
    bool m_buttonsAreInside;
    bool m_visible;
};
