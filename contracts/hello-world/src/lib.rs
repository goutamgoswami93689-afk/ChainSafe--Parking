#![no_std]

use soroban_sdk::{contract, contractimpl, contracttype, Env, Address, String};

// -----------------------------
// Data types
// -----------------------------
#[contracttype]
#[derive(Clone)]
pub struct ParkingSpot {
    pub owner: Address,
    pub location: String,
    pub price_per_hour: u64,
    pub is_available: bool,
}

#[contracttype]
#[derive(Clone)]
pub struct Booking {
    pub booking_id: u64,
    pub spot_owner: Address,
    pub renter: Address,
    pub location: String,
    pub start_time: u64,
    pub end_time: u64,
    pub total_price: u64,
    pub is_active: bool,
    pub is_paid: bool,
}

#[contracttype]
pub enum SpotKey {
    ByLocation(String),
}

#[contracttype]
pub enum BookingKey {
    ById(u64),
}

#[contract]
pub struct ChainSafeParking;

#[contractimpl]
impl ChainSafeParking {
    // Register a parking spot (owner must pass their Address and authorize)
    pub fn register_spot(env: Env, owner: Address, location: String, price_per_hour: u64) {
        // require owner's signature
        owner.require_auth();

        let store = env.storage().persistent();
        let key = SpotKey::ByLocation(location.clone());

        if store.get::<_, ParkingSpot>(&key).is_some() {
            panic!("Parking spot already registered");
        }

        let spot = ParkingSpot {
            owner,
            location,
            price_per_hour,
            is_available: true,
        };

        store.set(&key, &spot);
    }

    // Book a spot (renter must pass their Address and authorize)
    // Returns booking id
    pub fn book_spot(
        env: Env,
        renter: Address,
        location: String,
        start_time: u64,
        end_time: u64,
    ) -> u64 {
        renter.require_auth();

        if end_time <= start_time {
            panic!("Invalid rental period: end_time must be greater than start_time");
        }

        let store = env.storage().persistent();
        let spot_key = SpotKey::ByLocation(location.clone());

        let mut spot: ParkingSpot =
            store.get(&spot_key).unwrap_or_else(|| panic!("Spot not found"));

        if !spot.is_available {
            panic!("Spot is currently not available");
        }

        // compute duration in hours, rounding up
        let elapsed = end_time.saturating_sub(start_time);
        let duration_hours = (elapsed + 3599) / 3600; // round up
        let total_price = duration_hours.saturating_mul(spot.price_per_hour);

        // mark unavailable
        spot.is_available = false;
        store.set(&spot_key, &spot);

        // increment booking counter
        let count_key = String::from_str(&env, "booking_count");
        let mut booking_count: u64 = store.get(&count_key).unwrap_or(0);
        booking_count = booking_count.saturating_add(1);
        store.set(&count_key, &booking_count);

        let booking = Booking {
            booking_id: booking_count,
            spot_owner: spot.owner.clone(),
            renter,
            location,
            start_time,
            end_time,
            total_price,
            is_active: true,
            is_paid: false,
        };

        store.set(&BookingKey::ById(booking_count), &booking);

        booking_count
    }

    // Pay for booking (renter must authorize)
    pub fn pay_for_booking(env: Env, payer: Address, booking_id: u64) {
        payer.require_auth();

        let store = env.storage().persistent();
        let mut booking: Booking =
            store.get(&BookingKey::ById(booking_id)).unwrap_or_else(|| panic!("Booking not found"));

        if booking.renter != payer {
            panic!("Only the renter can pay for the booking");
        }
        if booking.is_paid {
            panic!("Booking already paid");
        }

        // Here you would integrate token transfer logic (not implemented)
        // e.g., transfer booking.total_price from payer to booking.spot_owner

        booking.is_paid = true;
        store.set(&BookingKey::ById(booking_id), &booking);
    }

    // End booking (can be called by spot owner or renter; caller must authorize)
    pub fn end_booking(env: Env, caller: Address, booking_id: u64) {
        caller.require_auth();

        let store = env.storage().persistent();
        let mut booking: Booking =
            store.get(&BookingKey::ById(booking_id)).unwrap_or_else(|| panic!("Booking not found"));

        if !booking.is_active {
            panic!("Booking already ended");
        }

        // allow only spot owner or renter to end
        if caller != booking.spot_owner && caller != booking.renter {
            panic!("Only spot owner or renter can end the booking");
        }

        // mark booking inactive
        booking.is_active = false;
        store.set(&BookingKey::ById(booking_id), &booking);

        // mark spot available again
        let spot_key = SpotKey::ByLocation(booking.location.clone());
        let mut spot: ParkingSpot =
            store.get(&spot_key).unwrap_or_else(|| panic!("Spot not found"));

        spot.is_available = true;
        store.set(&spot_key, &spot);
    }

    // Get spot info
    pub fn get_spot_info(env: Env, location: String) -> ParkingSpot {
        let store = env.storage().persistent();
        let key = SpotKey::ByLocation(location);
        store.get(&key).unwrap_or_else(|| panic!("Spot not found"))
    }

    // Get booking info
    pub fn get_booking_info(env: Env, booking_id: u64) -> Booking {
        env.storage()
            .persistent()
            .get(&BookingKey::ById(booking_id))
            .unwrap_or_else(|| panic!("Booking not found"))
    }
}
