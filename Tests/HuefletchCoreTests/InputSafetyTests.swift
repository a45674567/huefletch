import Testing
import HuefletchCore

struct InputSafetyTests {
    @Test func extremeScrollIsBoundedAndNextEventStillWorks() {
        for continuous in [true, false] {
            var scroll = ScrollStepAccumulator()
            for delta in [Double.greatestFiniteMagnitude, -Double.greatestFiniteMagnitude] {
                let steps = scroll.steps(lineDelta: delta, pointDelta: delta, isContinuous: continuous, isMomentum: false)
                #expect(steps == (delta > 0 ? 10 : -10))
            }
            #expect(scroll.steps(lineDelta: 1, pointDelta: 12, isContinuous: continuous, isMomentum: false) == 1)
        }
    }

    @Test func unrepresentableAdjustmentsCannotStallTheNextCommand() {
        let key = ParameterKey(scope: .develop, id: "Exposure")
        for delta in [1e40, Double.greatestFiniteMagnitude, -.infinity, .nan] {
            var buffer = IntentCoalescer()
            buffer.add(.adjust(key, delta: delta))
            buffer.add(.reset(key))
            #expect(buffer.flush() == [.reset(key)])
        }
    }
}
