add_subdirectory(panel)
add_subdirectory(capture)

target_sources(
  myshoot
  PRIVATE trayicon.h
          trayicon.cpp
          colorpickerwidget.h
          colorpickerwidget.cpp
          capture/capturetoolobjects.h
          capture/capturetoolobjects.cpp)
