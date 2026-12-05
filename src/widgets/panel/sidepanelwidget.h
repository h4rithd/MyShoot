// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2017-2019 Alejandro Sirgo Rica & Contributors
// SPDX-FileCopyrightText: 2026 MyShoot contributors

#pragma once

#include <QSpinBox>
#include <QVector>
#include <QWidget>

class QVBoxLayout;
class QSlider;
class QCheckBox;
class ColorDot;

constexpr int maxToolSize = 50;
constexpr int minSliderWidth = 100;

class SidePanelWidget : public QWidget
{
    Q_OBJECT

public:
    explicit SidePanelWidget(QPixmap* p, QWidget* parent = nullptr);

signals:
    void colorChanged(const QColor& color);
    void toolSizeChanged(int size);
    void togglePanel();
    void displayGridChanged(bool display);
    void gridSizeChanged(int size);

public slots:
    void onToolSizeChanged(int tool);
    void onColorChanged(const QColor& color);

private:
    QVBoxLayout* m_layout;
    QPixmap* m_pixmap;
    QColor m_color;
    QSpinBox* m_toolSizeSpin;
    QSlider* m_toolSizeSlider;
    QVector<ColorDot*> m_dots;
    int m_toolSize{};
    QCheckBox* m_gridCheck{ nullptr };
    QSpinBox* m_gridSizeSpin{ nullptr };
};
