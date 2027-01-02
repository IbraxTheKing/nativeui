cmake_minimum_required(VERSION 3.22)
project(courses CXX)

find_package(nativeui REQUIRED CONFIG)
add_library(courses SHARED ../../mobile/courses.cpp)
target_compile_features(courses PRIVATE cxx_std_17)
target_link_libraries(courses PRIVATE nativeui::nativeui)
