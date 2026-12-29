cmake_minimum_required(VERSION 3.21)
project(beacn LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(Qt6 REQUIRED COMPONENTS Core Gui Network Qml Quick QuickControls2 DBus Test)

# Everything but main.cpp, shared by the app and the tests, so each source
# compiles once and a new file in src/ needs no line here.
file(GLOB beacn_sources CONFIGURE_DEPENDS src/*.cpp src/*.h)
list(REMOVE_ITEM beacn_sources ${CMAKE_SOURCE_DIR}/src/main.cpp)
add_library(beacn_core STATIC ${beacn_sources})
target_include_directories(beacn_core PUBLIC src)
target_link_libraries(beacn_core PUBLIC
  Qt6::Core Qt6::Gui Qt6::Network Qt6::Qml Qt6::Quick Qt6::QuickControls2 Qt6::DBus)
target_compile_options(beacn_core PUBLIC -Wall -Wextra)

add_executable(beacn src/main.cpp src/resources.qrc)
target_link_libraries(beacn PRIVATE beacn_core)

# The tests load the real Main.qml, so they carry the resources too.
enable_testing()
add_executable(beacn_tests tests/beacn_tests.cpp src/resources.qrc)
target_link_libraries(beacn_tests PRIVATE beacn_core Qt6::Test)
add_test(NAME beacn_tests COMMAND beacn_tests)
set_tests_properties(beacn_tests PROPERTIES ENVIRONMENT QT_QPA_PLATFORM=offscreen)

# `cmake --install build --prefix ~/.local` puts the app in the launcher
# before it is packaged; a package installs the same files under /usr.
include(GNUInstallDirs)
install(TARGETS beacn RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
install(FILES share/beacn.desktop DESTINATION ${CMAKE_INSTALL_DATADIR}/applications)
install(FILES share/beacn.svg DESTINATION ${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps)
install(FILES LICENSE DESTINATION ${CMAKE_INSTALL_DATADIR}/licenses/beacn)

# Rust owns the devices and the PipeWire connection. The two native panels
# speak the same JSON protocol to the one service for this login.
find_program(CARGO cargo REQUIRED HINTS "$ENV{HOME}/.cargo/bin")
file(GLOB_RECURSE beacn_core_files CONFIGURE_DEPENDS core/*)
add_custom_command(
  OUTPUT ${CMAKE_BINARY_DIR}/beacnctl
  COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_SOURCE_DIR}/target
    ${CARGO} build --release --locked
  COMMAND ${CMAKE_COMMAND} -E copy ${CMAKE_SOURCE_DIR}/target/release/beacnctl ${CMAKE_BINARY_DIR}/beacnctl
  DEPENDS Cargo.toml Cargo.lock ${beacn_core_files}
  WORKING_DIRECTORY ${CMAKE_SOURCE_DIR})
add_custom_target(beacn_daemon ALL DEPENDS ${CMAKE_BINARY_DIR}/beacnctl)
add_dependencies(beacn beacn_daemon)
add_dependencies(beacn_tests beacn_daemon)
add_test(NAME rust_tests COMMAND ${CARGO} test --locked WORKING_DIRECTORY ${CMAKE_SOURCE_DIR})
file(GLOB_RECURSE ui_files CONFIGURE_DEPENDS src/ui/*.qml src/ui/*.js)
foreach(host beacn beacn_tests)
  qt_add_resources(${host} "ui" PREFIX "/" BASE "${CMAKE_SOURCE_DIR}/src" FILES ${ui_files})
endforeach()
install(PROGRAMS ${CMAKE_BINARY_DIR}/beacnctl DESTINATION ${CMAKE_INSTALL_BINDIR})
install(FILES share/Pixelarticons.LICENSE DESTINATION ${CMAKE_INSTALL_DATADIR}/licenses/beacn)
install(FILES share/beacn.service share/beacn.path DESTINATION ${CMAKE_INSTALL_DATADIR}/beacn)

add_custom_target(beacn_panel ALL
  COMMAND ${CMAKE_SOURCE_DIR}/bin/stage-panel ${CMAKE_BINARY_DIR}/beacn.control
  WORKING_DIRECTORY ${CMAKE_SOURCE_DIR})
install(DIRECTORY ${CMAKE_BINARY_DIR}/beacn.control DESTINATION ${CMAKE_INSTALL_DATADIR}/beacn)

find_package(Python3 REQUIRED COMPONENTS Interpreter)
add_test(NAME client_session COMMAND ${Python3_EXECUTABLE} ${CMAKE_SOURCE_DIR}/tests/session.py ${CMAKE_BINARY_DIR})
set_tests_properties(client_session PROPERTIES TIMEOUT 30)

# Quickshell is optional on other desktops. Test its real directory watcher
# when installed, using synthetic seat entries in a private runtime.
find_program(QUICKSHELL_PROGRAM quickshell)
if(QUICKSHELL_PROGRAM)
  add_test(NAME usb_presence COMMAND bash ${CMAKE_CURRENT_SOURCE_DIR}/tests/usb-presence.sh
    ${CMAKE_CURRENT_SOURCE_DIR}/share/beacn.control/UsbPresence.qml "${QUICKSHELL_PROGRAM}")
  set_tests_properties(usb_presence PROPERTIES TIMEOUT 20)
  add_test(NAME bar_session COMMAND bash ${CMAKE_CURRENT_SOURCE_DIR}/tests/bar-session.sh
    ${CMAKE_CURRENT_SOURCE_DIR}/share/beacn.control ${CMAKE_BINARY_DIR}/beacnctl "${QUICKSHELL_PROGRAM}")
  set_tests_properties(bar_session PROPERTIES TIMEOUT 40)
endif()
