add_subdirectory(panel)
add_subdirectory(capture)

target_sources(
  myshoot
  PRIVATE trayicon.h
          trayicon.cpp
          pinwidget.h
          pinwidget.cpp
          capture/capturetoolobjects.h
          capture/capturetoolobjects.cpp)
