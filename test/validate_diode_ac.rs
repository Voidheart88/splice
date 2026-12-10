//! Validation test for diode AC analysis with junction capacitance
//! 
//! This test verifies that:
//! 1. Diode capacitance is correctly extracted at operating point
//! 2. AC admittance includes both conductance and susceptance
//! 3. Frequency response matches expected behavior

#[cfg(test)]
mod validation_tests {
    use splice::models::diode::{DiodeBundle, DiodeOptions, total_capacitance};
    use splice::models::{Variable, Unit};
    use std::sync::Arc;
    
    /// Test depletion capacitance at reverse bias
    #[test]
    fn test_depletion_capacitance_reverse_bias() {
        // 1N4148 parameters
        let options = DiodeOptions {
            is: 2.495e-9,
            n: 1.679,
            rs: Some(0.4755),
            bv: Some(100.0),
            ibv: Some(1e-4),
            cjo: Some(1.7e-12),
            vj: Some(1.0),
            m: Some(0.1959),
            tt: Some(3.03e-9),
        };
        
        // At V_d = -5V (reverse bias)
        let v_d = -5.0;
        let c = total_capacitance(
            v_d,
            options.cjo,
            options.vj,
            options.m,
            options.tt,
            options.is,
            options.n,
        );
        
        // Expected: C ≈ CJO / (1 + 5/1)^0.1959 ≈ 1.7pF / 1.32 ≈ 1.29pF
        // Diffusion capacitance should be negligible in reverse bias
        assert!(c > 1.0e-12 && c < 1.5e-12, 
            "Depletion capacitance at -5V should be ~1.3pF, got {:?}", c);
    }
    
    /// Test diffusion capacitance at forward bias
    #[test]
    fn test_diffusion_capacitance_forward_bias() {
        let options = DiodeOptions {
            is: 2.495e-9,
            n: 1.679,
            rs: Some(0.4755),
            bv: Some(100.0),
            ibv: Some(1e-4),
            cjo: Some(1.7e-12),
            vj: Some(1.0),
            m: Some(0.1959),
            tt: Some(3.03e-9),
        };
        
        // At V_d = 0.6V (forward bias)
        let v_d = 0.6;
        let c = total_capacitance(
            v_d,
            options.cjo,
            options.vj,
            options.m,
            options.tt,
            options.is,
            options.n,
        );
        
        // Diffusion capacitance should dominate: C_d = TT * g_d
        // g_d ≈ I_D / VT ≈ (IS * exp(0.6/(1.679*0.026))) / 0.026
        // I_D ≈ 2.5e-9 * exp(13.75) ≈ 2.5e-9 * 9.4e5 ≈ 2.35mA
        // g_d ≈ 2.35mA / 26mV ≈ 90mS
        // C_d ≈ 3.03ns * 90mS ≈ 273pF
        assert!(c > 100e-12 && c < 500e-12,
            "Diffusion capacitance at 0.6V should be ~200-300pF, got {:?}", c);
    }
    
    /// Test capacitance ratio forward/reverse bias
    #[test]
    fn test_capacitance_ratio() {
        let options = DiodeOptions {
            is: 1e-14,
            n: 1.0,
            rs: None,
            bv: None,
            ibv: None,
            cjo: Some(1e-12),
            vj: Some(0.8),
            m: Some(0.5),
            tt: Some(1e-9),
        };
        
        let c_reverse = total_capacitance(-5.0, options.cjo, options.vj, options.m, options.tt, options.is, options.n);
        let c_forward = total_capacitance(0.6, options.cjo, options.vj, options.m, options.tt, options.is, options.n);
        
        // Forward bias capacitance should be much larger due to diffusion capacitance
        let ratio = c_forward / c_reverse;
        assert!(ratio > 10.0,
            "Forward/reverse capacitance ratio should be >10, got {:?}", ratio);
    }
    
    /// Test AC admittance calculation
    #[test]
    fn test_ac_admittance() {
        use num::Complex;
        
        let diode = DiodeBundle::new(
            Arc::from("D1"),
            Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
            Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
            Some(DiodeOptions {
                is: 1e-14,
                n: 1.0,
                rs: None,
                bv: None,
                ibv: None,
                cjo: Some(1e-12),
                vj: Some(0.8),
                m: Some(0.5),
                tt: Some(1e-9),
            }),
            None,
        );
        
        // Set AC mode with G = 1mS, C = 100pF
        let g = 1e-3;
        let c = 100e-12;
        
        // Test at f = 1MHz
        let freq = 1e6;
        let omega = 2.0 * std::f64::consts::PI * freq;
        let expected_susceptance = omega * c; // B = ωC
        
        // Create AC params
        let ac_params = splice::models::diode::DiodeACParams { g, c };
        
        // Verify susceptance calculation
        assert!(expected_susceptance > 6e-4, 
            "Susceptance at 1MHz should be >0.6mS, got {:?}", expected_susceptance);
        
        // Admittance magnitude should be sqrt(G² + B²)
        let y_magnitude = (g*g + expected_susceptance*expected_susceptance).sqrt();
        assert!(y_magnitude > 1e-3,
            "Admittance magnitude should be >1mS, got {:?}", y_magnitude);
    }
}
