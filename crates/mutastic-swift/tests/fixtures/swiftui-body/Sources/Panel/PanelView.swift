import SwiftUI

/// What the panel shows: a stand-in model with the flags a big view reads.
@MainActor
@Observable
final class Station {
  var itemsSupported = false
  var previousSupported = false
  var nextSupported = false
  var backSupported = false
  var forwardSupported = false
  var typing = false
  var items: [String] = []
  var picture: Int?
  var playing: String?
  var shake = false
  var pinned = false
  var linkedName: String?

  func send(_ code: Int, seconds: Int = 0) {}
  func open(_ name: String) {}
}

enum Key { case up, down, left, right, select, menu, home, play }

struct PanelView: View {
  @State var station = Station()
  @State var showCode = false
  @State var showList = false
  @State var padEnabled = false
  @State var padMode = false
  @State var hovered = false
  @State var expanded = false
  @State var pulse = false
  @State var breathing = false
  @State var tintIcons = false
  @State var hideOthers = false
  @State var special = false
  @State var celebrating = false
  @FocusState var focused: Bool
  let width: CGFloat = 220
  let drawerHeight: CGFloat = 180
  let bandHeight: CGFloat = 130

  var header: some View { Text("Header") }
  var codeEntry: some View { Text("Code") }
  var list: some View { Text("List") }
  var pad: some View { Text("Pad") }
  var arrows: some View { Text("Arrows") }
  var picturePanel: some View { Text("Picture") }
  var divider: some View { Divider() }
  var slider: some View { Text("Slider") }
  var handle: some View { Text("Handle") }

  func button(symbol: String, label: String, key: Key) -> some View {
    Button(label) { press(key) }
  }

  func press(_ key: Key) {}
  func arrow(_ key: Key, modifiers: EventModifiers) -> KeyPress.Result { .handled }
  func change(by amount: Double) {}
  func tapped(_ title: String) {}
  func find(_ modifiers: EventModifiers) -> KeyPress.Result { .ignored }

  var body: some View {
    VStack(spacing: 0) {
      VStack(spacing: 0) {
        header
          .padding(.horizontal, 16)
          .padding(.top, 12)
          .padding(.bottom, 4)

        if showCode {
          codeEntry
            .padding(.top, 8)
            .padding(.horizontal, 16)
            .transition(.opacity)
        } else if showList {
          list
            .padding(.top, 8)
            .padding(.horizontal, 8)
            .transition(.opacity)
        } else if padEnabled && padMode {
          pad
            .padding(.top, 8)
            .padding(.horizontal, 16)
            .transition(.opacity)
        } else {
          let showPicture = station.picture != nil
            && !hovered
          ZStack {
            arrows.opacity(showPicture ? 0 : 1)
            picturePanel.opacity(showPicture ? 1 : 0)
          }
          .animation(.easeInOut(duration: 0.75), value: showPicture)
          .padding(.top, 8)
          .padding(.horizontal, 16)
          .clipped()
          .contentShape(Rectangle())
          .onHover { hovered = $0 }
        }

        if padEnabled {
          divider
            .padding(.horizontal, 16)
            .padding(.top, 10)
        }

        HStack(spacing: 0) {
          button(symbol: "chevron.left", label: "Menu", key: .menu)
          button(symbol: "tv", label: "Home", key: .home)
        }
        .padding(.horizontal, 8)
        .padding(.top, 14)

        if station.itemsSupported {
          slider
            .padding(.horizontal, 16)
            .padding(.top, 8)
        }

        Spacer().frame(height: 20)
      }
      .contentShape(Rectangle())
      .compositingGroup()
      .clipShape(
        UnevenRoundedRectangle(
          topLeadingRadius: 24, bottomLeadingRadius: 0,
          bottomTrailingRadius: 0, topTrailingRadius: 24)
      )
      .overlay(alignment: .bottom) {
        Rectangle()
          .fill(Color(white: 0.12))
          .frame(height: 1)
          .opacity(expanded && !station.items.isEmpty ? 1 : 0)
      }
      .simultaneousGesture(
        DragGesture(minimumDistance: 5)
          .onChanged { _ in
            if !station.pinned {
              station.pinned = true
            }
          }
      )
      .zIndex(2)

      Text(station.items.first ?? "")
        .foregroundStyle(tintIcons ? Color.accentColor : Color.primary)
        .frame(
          width: width,
          height: expanded && !station.items.isEmpty ? drawerHeight : 0
        )
        .clipped()
        .zIndex(0)

      ZStack {
        if let title = station.playing {
          Text(title)
            .drawingGroup()
            .scaleEffect(pulse ? 1.03 : (breathing ? 1.02 : 1.0))
            .animation(.easeInOut, value: breathing)
            .contentShape(Rectangle())
            .onTapGesture { tapped(title) }
        }
      }
      .frame(width: width, height: bandHeight)
      .background(
        UnevenRoundedRectangle(
          topLeadingRadius: 0, bottomLeadingRadius: 24,
          bottomTrailingRadius: 24, topTrailingRadius: 0
        )
        .fill(Color(white: 0.08))
      )
      .contentShape(Rectangle())
      .simultaneousGesture(
        DragGesture(minimumDistance: 5)
          .onChanged { _ in
            if !station.pinned {
              station.pinned = true
            }
          }
      )
      .overlay(alignment: .top) {
        handle
          .opacity(!station.items.isEmpty ? 1 : 0)
      }
    }
    .frame(width: width)
    .onChange(of: station.shake) { _, shake in
      if shake {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
          station.shake = false
        }
      }
    }
    .overlay {
      if celebrating {
        Text("*")
          .frame(width: width)
      }
    }
    .contentShape(Rectangle())
    .background(Color.black.opacity(0.001).frame(width: width))
    .focusable()
    .focused($focused)
    .focusEffectDisabled()
    .onKeyPress(.upArrow, phases: .down) { press in arrow(.up, modifiers: press.modifiers) }
    .onKeyPress(.downArrow, phases: .down) { press in arrow(.down, modifiers: press.modifiers) }
    .onKeyPress(.leftArrow, phases: .down) { press in arrow(.left, modifiers: press.modifiers) }
    .onKeyPress(.rightArrow, phases: .down) { press in arrow(.right, modifiers: press.modifiers) }
    .onKeyPress(.return) { expanded ? .ignored : { press(.select); return .handled }() }
    .onKeyPress(.escape) {
      if special {
        special = false
        return .handled
      }
      if expanded { withAnimation { expanded = false }; return .handled }
      press(.menu); return .handled
    }
    .onKeyPress(.space) { expanded ? .ignored : { press(.play); return .handled }() }
    .onKeyPress(characters: .init(charactersIn: "m")) { _ in
      expanded ? .ignored : { press(.menu); return .handled }()
    }
    .onKeyPress(characters: .init(charactersIn: "h")) { _ in
      expanded ? .ignored : { press(.home); return .handled }()
    }
    .onKeyPress(characters: .init(charactersIn: "p")) { _ in
      expanded ? .ignored : { press(.play); return .handled }()
    }
    .onKeyPress(characters: .init(charactersIn: "sS")) { press in
      if press.modifiers.contains(.command) && station.linkedName != nil && !expanded {
        special.toggle(); return .handled
      }
      return .ignored
    }
    .onKeyPress(characters: .init(charactersIn: "f")) { find($0.modifiers) }
    .onKeyPress(characters: .init(charactersIn: "t")) { _ in
      guard !expanded else { return .ignored }
      guard padEnabled else { return .ignored }
      padMode.toggle(); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "=+")) { _ in
      guard !expanded else { return .ignored }
      guard station.itemsSupported else { return .ignored }
      change(by: 0.05); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "-")) { _ in
      guard !expanded else { return .ignored }
      guard station.itemsSupported else { return .ignored }
      change(by: -0.05); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "[")) { _ in
      guard !expanded else { return .ignored }
      guard station.previousSupported else { return .ignored }
      station.send(4); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "]")) { _ in
      guard !expanded else { return .ignored }
      guard station.nextSupported else { return .ignored }
      station.send(3); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "{")) { _ in
      guard !expanded else { return .ignored }
      guard station.backSupported else { return .ignored }
      station.send(7, seconds: -10); return .handled
    }
    .onKeyPress(characters: .init(charactersIn: "}")) { _ in
      guard !expanded else { return .ignored }
      guard station.forwardSupported else { return .ignored }
      station.send(7, seconds: 10); return .handled
    }
    .ignoresSafeArea()
    .contentShape(Rectangle())
    .onChange(of: station.pinned) { _, pinned in
      if pinned, let window = NSApp.keyWindow {
        window.level = .floating
        window.hidesOnDeactivate = false
      }
    }
    .animation(.spring(response: 0.35, dampingFraction: 0.85), value: expanded)
    .animation(.easeInOut(duration: 0.2), value: station.typing)
    .animation(.easeInOut(duration: 0.2), value: showList)
    .animation(.easeInOut(duration: 0.2), value: showCode)
    .animation(.easeInOut(duration: 0.2), value: padMode)
    .animation(.easeInOut(duration: 0.2), value: station.itemsSupported)
    .animation(.easeInOut(duration: 0.3), value: station.playing != nil)
    .animation(.easeInOut(duration: 0.4), value: station.picture != nil)
    .animation(.easeInOut(duration: 0.2), value: station.linkedName != nil)
    .disabled(station.linkedName == nil && !special)
    .animation(.easeInOut(duration: 0.2), value: padEnabled && padMode)
    .animation(.easeInOut(duration: 0.2), value: station.items.count > 3)
    .allowsHitTesting(!station.typing && station.linkedName != nil)
    .animation(.easeInOut(duration: 0.2), value: hovered || celebrating)
    .animation(.easeInOut(duration: 0.2), value: station.items.isEmpty == false)
    .animation(.easeInOut(duration: 0.2), value: special != pulse)
    .disabled(station.typing && station.items.count < 2)
  }
}
