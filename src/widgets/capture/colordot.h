// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include <QColor>
#include <QWidget>

// A round colour swatch shown in the capture dock.
class ColorDot : public QWidget
{
    Q_OBJECT
public:
    explicit ColorDot(const QColor& color, QWidget* parent = nullptr);

    QColor color() const { return m_color; }
    void setSelected(bool selected);

signals:
    void picked(const QColor& color);

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void enterEvent(QEnterEvent* event) override;
    void leaveEvent(QEvent* event) override;

private:
    QColor m_color;
    bool m_selected = false;
    bool m_hovered = false;
};
